use super::wire::{self, dec, dec_opt};
use crate::exchange::{BookUpdate, StreamEvent, TradeEvent};
use crate::hl::ws::{WsEvent, WsManager};
use crate::market::book::RawLevel;
use crate::types::{Candle, MarketCtx, Side};
use parking_lot::RwLock;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::mpsc;

fn pipe<T: Send + 'static>(
    ws: &WsManager,
    sub: Value,
    mut f: impl FnMut(&Value) -> Vec<T> + Send + 'static,
) -> mpsc::UnboundedReceiver<StreamEvent<T>> {
    let mut s = ws.subscribe(sub);
    let (tx, rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                ev = s.rx.recv() => match ev {
                    Some(WsEvent::Data(d)) => {
                        for item in f(&d) {
                            if tx.send(StreamEvent::Data(item)).is_err() { return; }
                        }
                    }
                    Some(WsEvent::Reconnected) => { if tx.send(StreamEvent::Reset).is_err() { return; } }
                    None => return,
                },
                _ = tx.closed() => return,
            }
        }
    });
    rx
}

fn levels(v: Option<&Value>) -> Vec<RawLevel> {
    v.and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|l| {
                    Some(RawLevel {
                        px: dec(l.get("px").or_else(|| l.get("p"))?)?,
                        sz: dec(l.get("sz").or_else(|| l.get("s"))?)?,
                        n: l.get("n").and_then(|n| n.as_u64()).unwrap_or(0) as u32,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn idx_list(v: Option<&Value>) -> Vec<usize> {
    v.and_then(|a| a.as_array())
        .map(|a| a.iter().filter_map(|i| i.as_u64().map(|i| i as usize)).collect())
        .unwrap_or_default()
}

pub fn book(ws: &WsManager, coin: &str) -> mpsc::UnboundedReceiver<StreamEvent<BookUpdate>> {
    let coin = coin.to_string();
    let c2 = coin.clone();
    pipe(ws, json!({ "type": "l2", "c": coin }), move |d| {
        if let Some(s) = d.get("s") {
            if s.get("coin").and_then(|c| c.as_str()) != Some(c2.as_str()) {
                return vec![];
            }
            let lv = s.get("levels");
            return vec![BookUpdate::Snapshot {
                bids: levels(lv.and_then(|l| l.get(0))),
                asks: levels(lv.and_then(|l| l.get(1))),
                time: s.get("time").and_then(|t| t.as_i64()).unwrap_or(0),
            }];
        }
        let diff = match (d.get("u"), d.get("c").and_then(|c| c.as_str())) {
            (Some(u), _) => u.clone(),
            (None, Some(b64)) => match wire::inflate_b64(b64) {
                Some(v) => v,
                None => return vec![],
            },
            _ => return vec![],
        };
        if diff.get("c").and_then(|c| c.as_str()) != Some(c2.as_str()) {
            return vec![];
        }
        let l = diff.get("l");
        let r = diff.get("r");
        vec![BookUpdate::Diff {
            bids_removed: idx_list(r.and_then(|x| x.get(0))),
            asks_removed: idx_list(r.and_then(|x| x.get(1))),
            bids: levels(l.and_then(|x| x.get(0))),
            asks: levels(l.and_then(|x| x.get(1))),
            time: diff.get("t").and_then(|t| t.as_i64()).unwrap_or(0),
        }]
    })
}

pub fn trades(ws: &WsManager, coin: &str) -> mpsc::UnboundedReceiver<StreamEvent<Vec<TradeEvent>>> {
    let c2 = coin.to_string();
    pipe(ws, json!({ "type": "trades", "coin": coin }), move |d| {
        let list: Vec<TradeEvent> = d
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|t| t.get("coin").and_then(|c| c.as_str()) == Some(c2.as_str()))
                    .filter_map(|t| {
                        Some(TradeEvent {
                            px: dec(t.get("px")?)?,
                            sz: dec(t.get("sz")?)?,
                            side: if t.get("side")?.as_str()? == "B" { Side::Buy } else { Side::Sell },
                            time: t.get("time")?.as_i64()?,
                            tid: t.get("tid").and_then(|x| x.as_u64()).unwrap_or(0),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        if list.is_empty() {
            vec![]
        } else {
            vec![list]
        }
    })
}

pub fn parse_candle(c: &Value) -> Option<Candle> {
    Some(Candle {
        t: c.get("t")?.as_i64()?,
        o: dec(c.get("o")?)?,
        h: dec(c.get("h")?)?,
        l: dec(c.get("l")?)?,
        c: dec(c.get("c")?)?,
        v: dec(c.get("v")?)?,
        n: c.get("n").and_then(|n| n.as_i64()).unwrap_or(0),
    })
}

pub fn candles(ws: &WsManager, coin: &str, interval: &str) -> mpsc::UnboundedReceiver<StreamEvent<Candle>> {
    let (c2, i2) = (coin.to_string(), interval.to_string());
    pipe(ws, json!({ "type": "candle", "coin": coin, "interval": interval }), move |d| {
        let items: Vec<&Value> = match d {
            Value::Array(a) => a.iter().collect(),
            other => vec![other],
        };
        items
            .into_iter()
            .filter(|c| {
                c.get("s").and_then(|s| s.as_str()) == Some(c2.as_str())
                    && c.get("i").and_then(|s| s.as_str()) == Some(i2.as_str())
            })
            .filter_map(parse_candle)
            .collect()
    })
}

pub fn merge_ctx(into: &mut MarketCtx, v: &Value) {
    let set = |dst: &mut Option<rust_decimal::Decimal>, key: &str| {
        if let Some(x) = v.get(key) {
            *dst = dec_opt(x);
        }
    };
    set(&mut into.mark_px, "markPx");
    set(&mut into.mid_px, "midPx");
    set(&mut into.oracle_px, "oraclePx");
    set(&mut into.prev_day_px, "prevDayPx");
    set(&mut into.day_ntl_vlm, "dayNtlVlm");
    set(&mut into.day_base_vlm, "dayBaseVlm");
    set(&mut into.open_interest, "openInterest");
    set(&mut into.funding, "funding");
    set(&mut into.premium, "premium");
    set(&mut into.circulating_supply, "circulatingSupply");
    into.finalize();
}

pub fn active_ctx(ws: &WsManager, coin: &str) -> mpsc::UnboundedReceiver<StreamEvent<MarketCtx>> {
    let c2 = coin.to_string();
    pipe(ws, json!({ "type": "activeAssetCtx", "coin": coin }), move |d| {
        if d.get("coin").and_then(|c| c.as_str()) != Some(c2.as_str()) {
            return vec![];
        }
        let mut ctx = MarketCtx::default();
        if let Some(c) = d.get("ctx") {
            merge_ctx(&mut ctx, c);
        }
        vec![ctx]
    })
}

pub type DexCoins = Arc<RwLock<HashMap<String, Vec<String>>>>;

pub const UNKNOWN_PREFIX: &str = "?new:";

pub fn all_ctxs(ws: &WsManager, dex_coins: DexCoins) -> mpsc::UnboundedReceiver<StreamEvent<Vec<(String, MarketCtx)>>> {
    let (tx, rx) = mpsc::unbounded_channel();
    let mut pac = ws.subscribe(json!({ "type": "pac" }));
    let mut sac = ws.subscribe(json!({ "type": "sac" }));
    tokio::spawn(async move {
        let mut perp: HashMap<(String, usize), MarketCtx> = HashMap::new();
        let mut spot: HashMap<String, MarketCtx> = HashMap::new();
        let mut known_coins = 0usize;
        loop {
            let (ev, is_pac) = tokio::select! {
                e = pac.rx.recv() => (e, true),
                e = sac.rx.recv() => (e, false),
                _ = tx.closed() => return,
            };
            let d = match ev {
                Some(WsEvent::Data(d)) => d,
                Some(WsEvent::Reconnected) => {
                    if tx.send(StreamEvent::Reset).is_err() { return; }
                    continue;
                }
                None => return,
            };
            let decoded = match d.as_str() {
                Some(b64) => match wire::inflate_b64(b64) { Some(v) => v, None => continue },
                None => (*d).clone(),
            };
            let mut changed = Vec::new();
            if is_pac {
                let map = dex_coins.read();
                let total: usize = map.values().map(|v| v.len()).sum();
                let remap = total != known_coins;
                known_coins = total;
                for pair in decoded.as_array().into_iter().flatten() {
                    let (Some(dex), Some(ctxs)) = (pair.get(0).and_then(|x| x.as_str()), pair.get(1).and_then(|x| x.as_array())) else { continue };
                    for (i, c) in ctxs.iter().enumerate() {
                        if c.as_object().map(|o| o.is_empty()).unwrap_or(true) { continue; }
                        let e = perp.entry((dex.to_string(), i)).or_default();
                        merge_ctx(e, c);
                        if let Some(coin) = map.get(dex).and_then(|v| v.get(i)) {
                            changed.push((coin.clone(), e.clone()));
                        } else if total > 0 {
                            changed.push((format!("{UNKNOWN_PREFIX}{dex}:{i}"), e.clone()));
                        }
                    }
                }
                if remap {
                    for ((dex, i), c) in &perp {
                        if let Some(coin) = map.get(dex).and_then(|v| v.get(*i)) {
                            changed.push((coin.clone(), c.clone()));
                        }
                    }
                }
            } else if let Some(obj) = decoded.as_object() {
                for (coin, c) in obj {
                    let e = spot.entry(coin.clone()).or_default();
                    merge_ctx(e, c);
                    changed.push((coin.clone(), e.clone()));
                }
            }
            if !changed.is_empty() && tx.send(StreamEvent::Data(changed)).is_err() {
                return;
            }
        }
    });
    rx
}
