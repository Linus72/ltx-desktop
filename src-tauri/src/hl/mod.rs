pub mod exchange_api;
pub mod info;
pub mod outcomes;
pub mod ratelimit;
pub mod signing;
pub mod streams;
pub mod wire;
pub mod ws;

#[cfg(test)]
mod signing_tests;

use crate::error::Result;
use crate::exchange::{BookUpdate, Exchange, Stream, TradeEvent, UniverseData};
use crate::network::Network;
use crate::types::{Candle, ConnectionInfo, MarginRule, MarginTier, Market, MarketCtx, MarketKind, PerpDexInfo};
use async_trait::async_trait;
use info::InfoClient;
use parking_lot::RwLock;
use rust_decimal::Decimal;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use streams::DexCoins;
use wire::dec;
use ws::WsManager;

pub const INTERVALS: &[&str] = &["1m", "3m", "5m", "15m", "30m", "1h", "2h", "4h", "8h", "12h", "1d", "3d", "1w", "1M"];

pub fn interval_ms(i: &str) -> i64 {
    const M: i64 = 60_000;
    match i {
        "1m" => M,
        "3m" => 3 * M,
        "5m" => 5 * M,
        "15m" => 15 * M,
        "30m" => 30 * M,
        "1h" => 60 * M,
        "2h" => 120 * M,
        "4h" => 240 * M,
        "8h" => 480 * M,
        "12h" => 720 * M,
        "1d" => 1440 * M,
        "3d" => 3 * 1440 * M,
        "1w" => 7 * 1440 * M,
        "1M" => 30 * 1440 * M,
        _ => M,
    }
}

pub struct Hyperliquid {
    net: Network,
    pub info: InfoClient,
    pub ws: WsManager,
    pub api: exchange_api::ExchangeApi,
    dex_coins: DexCoins,
    tokens: RwLock<HashMap<u64, String>>,
    pub token_ids: RwLock<HashMap<String, String>>,
}

impl Hyperliquid {
    pub fn new(net: Network) -> Self {
        let info = InfoClient::new(net);
        let api = exchange_api::ExchangeApi::new(net, info.http().clone());
        Self {
            net,
            info,
            api,
            ws: WsManager::start(net),
            dex_coins: Arc::new(RwLock::new(HashMap::new())),
            tokens: RwLock::new(HashMap::new()),
            token_ids: RwLock::new(HashMap::new()),
        }
    }

    pub fn network(&self) -> Network {
        self.net
    }

    pub fn dexs(&self) -> Vec<String> {
        self.dex_coins.read().keys().cloned().collect()
    }
}

fn margin_tables(meta: &Value) -> HashMap<u64, Vec<MarginTier>> {
    let mut out = HashMap::new();
    for t in meta.get("marginTables").and_then(|t| t.as_array()).into_iter().flatten() {
        let (Some(id), Some(body)) = (t.get(0).and_then(|i| i.as_u64()), t.get(1)) else { continue };
        let tiers = body
            .get("marginTiers")
            .and_then(|m| m.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| {
                        Some(MarginTier {
                            lower_bound: dec(x.get("lowerBound")?)?,
                            max_leverage: x.get("maxLeverage")?.as_u64()? as u32,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        out.insert(id, tiers);
    }
    out
}

fn parse_perps(
    meta: &Value,
    dex: &str,
    dex_index: u32,
    quote: &str,
    cats: &HashMap<String, String>,
) -> Vec<Market> {
    let tables = margin_tables(meta);
    let mut out = Vec::new();
    for (i, u) in meta.get("universe").and_then(|u| u.as_array()).into_iter().flatten().enumerate() {
        let Some(name) = u.get("name").and_then(|n| n.as_str()) else { continue };
        let sz_decimals = u.get("szDecimals").and_then(|s| s.as_u64()).unwrap_or(0) as u32;
        let max_leverage = u.get("maxLeverage").and_then(|s| s.as_u64()).map(|x| x as u32);
        let table_id = u.get("marginTableId").and_then(|s| s.as_u64());
        let margin_tiers = match table_id {
            Some(id) => tables.get(&id).cloned().unwrap_or_else(|| {
                vec![MarginTier { lower_bound: Decimal::ZERO, max_leverage: max_leverage.unwrap_or(id as u32) }]
            }),
            None => vec![],
        };
        let margin_rule = match u.get("marginMode").and_then(|m| m.as_str()) {
            Some("strictIsolated") => MarginRule::StrictIsolated,
            Some("noCross") => MarginRule::NoCross,
            _ if u.get("onlyIsolated").and_then(|b| b.as_bool()).unwrap_or(false) => MarginRule::NoCross,
            _ => MarginRule::Normal,
        };
        let base = name.split_once(':').map(|(_, b)| b).unwrap_or(name).to_string();
        let asset_id = if dex.is_empty() { i as u32 } else { 100_000 + dex_index * 10_000 + i as u32 };
        out.push(Market {
            id: format!("perp:{name}"),
            kind: MarketKind::Perp,
            coin: name.to_string(),
            display: format!("{base}-{quote}"),
            base,
            quote: quote.to_string(),
            dex: dex.to_string(),
            asset_id,
            sz_decimals,
            px_decimals: 6u32.saturating_sub(sz_decimals),
            max_leverage,
            margin_tiers,
            margin_rule,
            delisted: u.get("isDelisted").and_then(|b| b.as_bool()).unwrap_or(false),
            categories: cats.get(name).map(|c| vec![c.clone()]).unwrap_or_default(),
            is_canonical: true,
        });
    }
    out
}

fn parse_spot(meta: &Value) -> (Vec<Market>, HashMap<u64, String>) {
    let mut tokens: HashMap<u64, (String, u32)> = HashMap::new();
    for t in meta.get("tokens").and_then(|t| t.as_array()).into_iter().flatten() {
        let (Some(idx), Some(name)) = (t.get("index").and_then(|i| i.as_u64()), t.get("name").and_then(|n| n.as_str())) else { continue };
        let szd = t.get("szDecimals").and_then(|s| s.as_u64()).unwrap_or(0) as u32;
        tokens.insert(idx, (name.to_string(), szd));
    }
    let mut out = Vec::new();
    for u in meta.get("universe").and_then(|u| u.as_array()).into_iter().flatten() {
        let (Some(name), Some(index)) = (u.get("name").and_then(|n| n.as_str()), u.get("index").and_then(|i| i.as_u64())) else { continue };
        let pair = u.get("tokens").and_then(|t| t.as_array());
        let base_i = pair.and_then(|p| p.first()).and_then(|x| x.as_u64());
        let quote_i = pair.and_then(|p| p.get(1)).and_then(|x| x.as_u64());
        let (Some(base), Some(quote)) = (base_i.and_then(|i| tokens.get(&i)), quote_i.and_then(|i| tokens.get(&i))) else { continue };
        out.push(Market {
            id: format!("spot:{name}"),
            kind: MarketKind::Spot,
            coin: name.to_string(),
            display: format!("{}/{}", base.0, quote.0),
            base: base.0.clone(),
            quote: quote.0.clone(),
            dex: String::new(),
            asset_id: 10_000 + index as u32,
            sz_decimals: base.1,
            px_decimals: 8u32.saturating_sub(base.1),
            max_leverage: None,
            margin_tiers: vec![],
            margin_rule: MarginRule::Normal,
            delisted: false,
            categories: vec!["spot".into()],
            is_canonical: u.get("isCanonical").and_then(|b| b.as_bool()).unwrap_or(false),
        });
    }
    let names = tokens.into_iter().map(|(k, v)| (k, v.0)).collect();
    (out, names)
}

fn ctx_from(v: &Value) -> MarketCtx {
    let mut c = MarketCtx::default();
    streams::merge_ctx(&mut c, v);
    c
}

#[async_trait]
impl Exchange for Hyperliquid {
    fn network(&self) -> Network {
        self.net
    }

    async fn load_universe(&self) -> Result<UniverseData> {
        let (dexs, metas, first, spot, cats, outcomes) = tokio::join!(
            self.info.info("perpDexs"),
            self.info.info("allPerpMetas"),
            self.info.post(json!({ "type": "metaAndAssetCtxs", "dex": "" }), 0),
            self.info.info("spotMetaAndAssetCtxs"),
            self.info.info("perpCategories"),
            self.info.info("outcomeMeta"),
        );
        let dexs = dexs?;
        let first = first?;
        let spot = spot?;
        let cats: HashMap<String, String> = cats
            .ok()
            .and_then(|v| v.as_array().cloned())
            .map(|a| {
                a.iter()
                    .filter_map(|p| Some((p.get(0)?.as_str()?.to_string(), norm_category(p.get(1)?.as_str()?))))
                    .collect()
            })
            .unwrap_or_default();

        let spot_meta = spot.get(0).cloned().unwrap_or(Value::Null);
        {
            let mut ids = self.token_ids.write();
            for t in spot_meta.get("tokens").and_then(|t| t.as_array()).into_iter().flatten() {
                if let (Some(n), Some(id)) = (t.get("name").and_then(|x| x.as_str()), t.get("tokenId").and_then(|x| x.as_str())) {
                    ids.insert(n.to_string(), id.to_string());
                }
            }
        }
        let (mut markets, token_names) = parse_spot(&spot_meta);
        *self.tokens.write() = token_names.clone();
        let mut ctxs: Vec<(String, MarketCtx)> = Vec::new();
        for c in spot.get(1).and_then(|c| c.as_array()).into_iter().flatten() {
            if let Some(coin) = c.get("coin").and_then(|x| x.as_str()) {
                ctxs.push((format!("spot:{coin}"), ctx_from(c)));
            }
        }

        let mut perp_dexs = Vec::new();
        let mut dex_coins: HashMap<String, Vec<String>> = HashMap::new();
        let meta_list: Vec<Value> = metas.ok().and_then(|m| m.as_array().cloned()).unwrap_or_default();
        for (idx, d) in dexs.as_array().into_iter().flatten().enumerate() {
            let (name, full) = if d.is_null() {
                (String::new(), "Hyperliquid".to_string())
            } else {
                (
                    d.get("name").and_then(|n| n.as_str()).unwrap_or_default().to_string(),
                    d.get("fullName").and_then(|n| n.as_str()).unwrap_or_default().to_string(),
                )
            };
            let mut meta = if idx == 0 {
                first.get(0).cloned()
            } else {
                meta_list.get(idx).map(|m| if m.is_array() { m.get(0).cloned().unwrap_or(Value::Null) } else { m.clone() })
            };
            if meta.is_none() && idx > 0 && !name.is_empty() {
                meta = self.info.post(json!({ "type": "meta", "dex": name }), 0).await.ok();
            }
            let Some(meta) = meta else { continue };
            let collateral = meta.get("collateralToken").and_then(|c| c.as_u64()).unwrap_or(0);
            let quote = if collateral == 0 {
                "USD".to_string()
            } else {
                token_names.get(&collateral).cloned().unwrap_or_else(|| "USD".into())
            };
            let perps = parse_perps(&meta, &name, idx as u32, &quote, &cats);
            dex_coins.insert(name.clone(), perps.iter().map(|m| m.coin.clone()).collect());
            markets.extend(perps);
            perp_dexs.push(PerpDexInfo { name, full_name: full, index: idx as u32 });
        }
        for (i, c) in first.get(1).and_then(|c| c.as_array()).into_iter().flatten().enumerate() {
            if let Some(coin) = dex_coins.get("").and_then(|v| v.get(i)) {
                ctxs.push((format!("perp:{coin}"), ctx_from(c)));
            }
        }
        if let Ok(o) = outcomes {
            let questions = outcomes::questions_by_outcome(&o);
            for x in o.get("outcomes").and_then(|a| a.as_array()).into_iter().flatten() {
                let Some(id) = x.get("outcome").and_then(|v| v.as_u64()) else { continue };
                let (short, side) = outcomes::label(x, questions.get(&id));
                let enc = id * 10;
                let coin = format!("#{enc}");
                markets.push(Market {
                    id: format!("outcome:{coin}"),
                    kind: MarketKind::Outcome,
                    display: format!("{short} · {side}"),
                    base: side,
                    quote: x.get("quoteToken").and_then(|v| v.as_str()).unwrap_or("USDC").to_string(),
                    dex: x.get("venue").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    asset_id: (100_000_000 + enc) as u32,
                    sz_decimals: 0,
                    px_decimals: 4,
                    max_leverage: None,
                    margin_tiers: vec![],
                    margin_rule: MarginRule::Normal,
                    delisted: false,
                    categories: vec!["outcome".into()],
                    is_canonical: false,
                    coin: coin.clone(),
                });
            }
        }
        *self.dex_coins.write() = dex_coins;
        let categories: BTreeSet<String> = cats.values().cloned().collect();
        Ok(UniverseData { markets, perp_dexs, categories: categories.into_iter().collect(), ctxs })
    }

    async fn candles(&self, coin: &str, interval: &str, start: i64, end: i64) -> Result<Vec<Candle>> {
        let n = ((end - start) / interval_ms(interval)).clamp(1, 5000) as u32;
        let v = self
            .info
            .post(
                json!({ "type": "candleSnapshot", "req": { "coin": coin, "interval": interval, "startTime": start, "endTime": end } }),
                n / 60,
            )
            .await?;
        Ok(v.as_array().map(|a| a.iter().filter_map(streams::parse_candle).collect()).unwrap_or_default())
    }

    fn intervals(&self) -> &'static [&'static str] {
        INTERVALS
    }

    fn book_stream(&self, coin: &str) -> Stream<BookUpdate> {
        streams::book(&self.ws, coin)
    }

    fn trade_stream(&self, coin: &str) -> Stream<Vec<TradeEvent>> {
        streams::trades(&self.ws, coin)
    }

    fn candle_stream(&self, coin: &str, interval: &str) -> Stream<Candle> {
        streams::candles(&self.ws, coin, interval)
    }

    fn ctx_stream(&self, coin: &str) -> Stream<MarketCtx> {
        streams::active_ctx(&self.ws, coin)
    }

    fn all_ctx_stream(&self) -> Stream<Vec<(String, MarketCtx)>> {
        streams::all_ctxs(&self.ws, self.dex_coins.clone())
    }

    fn connection(&self) -> tokio::sync::watch::Receiver<ConnectionInfo> {
        self.ws.state()
    }
    fn reconnect(&self) {
        self.ws.reconnect();
    }
}

fn norm_category(c: &str) -> String {
    let c = c.trim().to_lowercase();
    match c.as_str() {
        "stock" => "stocks".into(),
        "index" => "indices".into(),
        "commodity" => "commodities".into(),
        "rate" => "rates".into(),
        _ => c,
    }
}
