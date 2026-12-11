use crate::db::Db;
use crate::error::Result;
use crate::exchange::{BookUpdate, Exchange, Stream, TradeEvent, UniverseData};
use crate::market::book::{OrderBook, RawLevel};
use crate::market::rounding::{round_px_nearest, round_sz, tick_at, to_wire};
use crate::market::universe::UniverseService;
use crate::network::Network;
use crate::trading::risk::{check, Check, Context};
use crate::types::*;
use parking_lot::Mutex;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use std::str::FromStr;

fn d(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

fn market(kind: MarketKind, sz_decimals: u32) -> Market {
    Market {
        id: "perp:BTC".into(),
        kind,
        coin: "BTC".into(),
        display: "BTC-USD".into(),
        base: "BTC".into(),
        quote: "USD".into(),
        dex: String::new(),
        asset_id: 0,
        sz_decimals,
        px_decimals: if kind == MarketKind::Spot { 8 - sz_decimals } else { 6 - sz_decimals },
        max_leverage: Some(40),
        margin_tiers: vec![],
        margin_rule: MarginRule::Normal,
        delisted: false,
        categories: vec![],
        is_canonical: true,
    }
}

#[test]
fn rounding_prices_follow_tick_rules() {
    let btc = market(MarketKind::Perp, 5);
    assert_eq!(round_px_nearest(&btc, d("123456")), d("123456"));
    assert_eq!(round_px_nearest(&btc, d("12345.67")), d("12346"));
    let eth = market(MarketKind::Perp, 1);
    assert_eq!(round_px_nearest(&eth, d("1234.56")), d("1234.6"));
    let small = market(MarketKind::Perp, 0);
    let r = round_px_nearest(&small, d("0.0012345"));
    assert!(r.scale() <= 6);
    assert_eq!(r, d("0.001234"));
    let sz1 = market(MarketKind::Perp, 1);
    assert_eq!(round_px_nearest(&sz1, d("0.012345")).scale(), 5);
    let spot = market(MarketKind::Spot, 0);
    assert_eq!(round_px_nearest(&spot, d("0.00012345")), d("0.00012345"));
    assert_eq!(tick_at(&btc, d("60000")), d("1"));
}

#[test]
fn rounding_sizes_and_wire_format() {
    let m = market(MarketKind::Perp, 3);
    assert_eq!(round_sz(&m, d("1.23456")), d("1.234"));
    assert_eq!(round_sz(&m, d("0.0009")), d("0"));
    assert_eq!(to_wire(d("1100.0")), "1100");
    assert_eq!(to_wire(d("0.10")), "0.1");
    assert_eq!(to_wire(d("-0.0")), "0");
}

fn limits() -> RiskLimits {
    RiskLimits { max_order_usd: dec!(1000), max_leverage: 10, max_price_deviation_pct: dec!(5) }
}

fn ctx<'a>(l: &'a RiskLimits, m: &'a Market, pos: Option<&'a Position>) -> Context<'a> {
    Context { limits: l, market: m, mark: Some(dec!(100)), position: pos, leverage: Some(5), closing: false, emergency: None }
}

fn order(is_buy: bool, px: &str, sz: &str, reduce_only: bool) -> Check {
    Check { is_buy, px: d(px), sz: d(sz), reduce_only, is_trigger: false, is_market: false }
}

fn position(long: bool, size: &str) -> Position {
    Position {
        market_id: "perp:BTC".into(),
        coin: "BTC".into(),
        dex: String::new(),
        szi: if long { d(size) } else { -d(size) },
        size: d(size),
        is_long: long,
        entry_px: Some(dec!(100)),
        mark_px: Some(dec!(100)),
        position_value: dec!(0),
        unrealized_pnl: dec!(0),
        roe_pct: dec!(0),
        liq_px: None,
        margin_used: dec!(0),
        leverage: 5,
        is_cross: true,
        max_leverage: Some(40),
        funding_since_open: None,
        tp: None,
        sl: None,
        tp_pnl: None,
        sl_pnl: None,
        tps: vec![],
    }
}

#[test]
fn risk_max_order_size() {
    let (l, m) = (limits(), market(MarketKind::Perp, 3));
    assert!(check(&ctx(&l, &m, None), &[order(true, "100", "5", false)]).is_ok());
    assert!(check(&ctx(&l, &m, None), &[order(true, "100", "11", false)]).is_err());
    let mut c = ctx(&l, &m, None);
    c.closing = true;
    assert!(check(&c, &[order(true, "100", "11", false)]).is_ok());
}

#[test]
fn risk_leverage_and_deviation() {
    let (l, m) = (limits(), market(MarketKind::Perp, 3));
    let mut c = ctx(&l, &m, None);
    c.leverage = Some(20);
    assert!(check(&c, &[order(true, "100", "1", false)]).is_err());
    let c = ctx(&l, &m, None);
    assert!(check(&c, &[order(true, "106", "1", false)]).is_err());
    assert!(check(&c, &[order(true, "94", "1", false)]).is_ok());
    assert!(check(&c, &[order(false, "94", "1", false)]).is_err());
}

#[test]
fn risk_reduce_only_plausibility() {
    let (l, m) = (limits(), market(MarketKind::Perp, 3));
    assert!(check(&ctx(&l, &m, None), &[order(false, "100", "1", true)]).is_err());
    let long = position(true, "2");
    assert!(check(&ctx(&l, &m, Some(&long)), &[order(false, "100", "1", true)]).is_ok());
    assert!(check(&ctx(&l, &m, Some(&long)), &[order(true, "100", "1", true)]).is_err());
    assert!(check(&ctx(&l, &m, Some(&long)), &[order(false, "100", "3", true)]).is_err());
    let spot = market(MarketKind::Spot, 2);
    assert!(check(&ctx(&l, &spot, Some(&long)), &[order(false, "100", "1", true)]).is_err());
    let outcome = market(MarketKind::Outcome, 0);
    assert!(check(&ctx(&l, &outcome, None), &[order(true, "100", "1", false)]).is_err());
}

fn lv(px: &str, sz: &str) -> RawLevel {
    RawLevel { px: d(px), sz: d(sz), n: 1 }
}

#[test]
fn book_snapshot_diff_and_view() {
    let mut b = OrderBook::default();
    b.snapshot(vec![lv("100", "1"), lv("99", "2"), lv("98", "3")], vec![lv("101", "1"), lv("102", "2")], 1);
    assert_eq!(b.best_bid(), Some(d("100")));
    assert_eq!(b.best_ask(), Some(d("101")));
    b.remove_indexes(true, &[0]);
    b.upsert(true, d("99"), d("5"));
    b.upsert(true, d("97"), d("1"));
    let v = b.view(10, Decimal::ZERO);
    assert_eq!(v.bids.iter().map(|l| l.px).collect::<Vec<_>>(), vec![d("99"), d("98"), d("97")]);
    assert_eq!(v.bids[0].sz, d("5"));
    assert_eq!(v.bids[2].cum, d("9"));
    assert_eq!(v.spread, Some(d("2")));
    let g = b.view(10, d("5"));
    assert_eq!(g.bids[0].px, d("95"));
    assert_eq!(g.bids[0].sz, d("9"));
    assert_eq!(g.asks[0].px, d("105"));
    let (avg, worst) = b.sweep(true, d("2")).unwrap();
    assert_eq!(avg, d("101.5"));
    assert_eq!(worst, d("102"));
}

struct Mock {
    markets: Mutex<Vec<Market>>,
}

fn empty<T>() -> Stream<T> {
    tokio::sync::mpsc::unbounded_channel().1
}

#[async_trait::async_trait]
impl Exchange for Mock {
    fn network(&self) -> Network {
        Network::Testnet
    }
    async fn load_universe(&self) -> Result<UniverseData> {
        Ok(UniverseData { markets: self.markets.lock().clone(), perp_dexs: vec![], categories: vec![], ctxs: vec![] })
    }
    async fn candles(&self, _: &str, _: &str, _: i64, _: i64) -> Result<Vec<Candle>> {
        Ok(vec![])
    }
    fn intervals(&self) -> &'static [&'static str] {
        &[]
    }
    fn book_stream(&self, _: &str) -> Stream<BookUpdate> {
        empty()
    }
    fn trade_stream(&self, _: &str) -> Stream<Vec<TradeEvent>> {
        empty()
    }
    fn candle_stream(&self, _: &str, _: &str) -> Stream<Candle> {
        empty()
    }
    fn ctx_stream(&self, _: &str) -> Stream<MarketCtx> {
        empty()
    }
    fn all_ctx_stream(&self) -> Stream<Vec<(String, MarketCtx)>> {
        empty()
    }
    fn connection(&self) -> tokio::sync::watch::Receiver<ConnectionInfo> {
        tokio::sync::watch::channel(ConnectionInfo {
            status: ConnStatus::Connected,
            latency_ms: None,
            network: Network::Testnet,
            stale: false,
            reconnects: 0,
            issue: None,
        })
        .1
    }
}

fn named(id: &str) -> Market {
    let mut m = market(MarketKind::Perp, 2);
    m.id = format!("perp:{id}");
    m.coin = id.into();
    m
}

#[tokio::test]
async fn universe_diff_detects_new_and_delisted() {
    let path = std::env::temp_dir().join(format!("ltx-test-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let db = Db::open(&path).unwrap();
    let ex = Mock { markets: Mutex::new(vec![named("BTC"), named("ETH")]) };
    let svc = UniverseService::new(&db, Network::Testnet);
    let first = svc.refresh(&ex, &db).await.unwrap();
    assert!(first.added.is_empty());
    assert!(!svc.snapshot(&Default::default()).markets.iter().any(|m| m.is_new));
    svc.state.write().baseline = Some(crate::market::universe::now_ms() - 3_600_000);
    *ex.markets.lock() = vec![named("BTC"), named("SOL")];
    let second = svc.refresh(&ex, &db).await.unwrap();
    assert_eq!(second.added, vec!["perp:SOL".to_string()]);
    assert_eq!(second.delisted, vec!["perp:ETH".to_string()]);
    let snap = svc.snapshot(&Default::default());
    assert!(snap.markets.iter().find(|m| m.market.id == "perp:SOL").unwrap().is_new);
    assert!(snap.markets.iter().find(|m| m.market.id == "perp:ETH").unwrap().market.delisted);
    let reloaded = UniverseService::new(&db, Network::Testnet);
    assert_eq!(reloaded.state.read().stored.len(), 3);
    let _ = std::fs::remove_file(&path);
}

#[test]
#[ignore]
fn bench_order_path() {
    use crate::hl::signing::sign_l1;
    use crate::trading::preview::{build, Inputs};
    use crate::trading::risk::to_checks;
    use alloy::signers::local::PrivateKeySigner;
    use serde_json::json;
    use std::time::Instant;

    let m = market(MarketKind::Perp, 5);
    let mut book = OrderBook::default();
    let lv = |p: &str, s: &str| RawLevel { px: d(p), sz: d(s), n: 3 };
    book.snapshot(
        (0..20).map(|i| lv(&format!("{}", 60000 - i), "0.5")).collect(),
        (0..20).map(|i| lv(&format!("{}", 60001 + i), "0.5")).collect(),
        1,
    );
    let limits = limits();
    let signer: PrivateKeySigner = "0x0123456789012345678901234567890123456789012345678901234567890123".parse().unwrap();
    let draft = OrderDraft {
        market_id: m.id.clone(),
        side: Side::Buy,
        kind: OrderKind::Limit,
        tif: Tif::Gtc,
        px: Some(d("59990")),
        trigger_px: None,
        size: Some(d("0.01")),
        size_unit: SizeUnit::Base,
        size_pct: None,
        reduce_only: false,
        tp: Some(d("61000")),
        sl: Some(d("59000")),
        tps: None,
        scale: None,
        twap: None,
        setup: None,
        stop_mode: None,
        auto: None,
        targets: None,
    };
    let inputs = Inputs {
        market: &m,
        mark: Some(d("60000")),
        book: Some(&book),
        slippage_pct: d("1"),
        available_base: Some(d("1")),
        leverage: Some(5),
        is_cross: true,
        fees: Some((d("0.00045"), d("0.00015"))),
        cross_free: Some(d("10000")),
        limits: Some(&limits),
        position: None,
        stop_mode: crate::types::StopMode::Exchange,
        pro: None,
        one_r: None,
    };
    let n = 2000u32;
    for _ in 0..50 {
        let _ = build(&draft, &inputs);
    }
    let t = Instant::now();
    for i in 0..n {
        let p = build(&draft, &inputs);
        let ctx = Context { limits: &limits, market: &m, mark: Some(d("60000")), position: None, leverage: Some(5), closing: false, emergency: None };
        check(&ctx, &to_checks(&draft, &p)).unwrap();
        let action = json!({"type":"order","orders":[{"a":0,"b":true,"p":"59990","s":"0.01","r":false,"t":{"limit":{"tif":"Gtc"}}}],"grouping":"normalTpsl"});
        let _ = sign_l1(&signer, Network::Testnet, &action, 1_700_000_000_000 + i as u64, None, None).unwrap();
    }
    let per = t.elapsed() / n;
    let t2 = Instant::now();
    for _ in 0..n {
        let _ = book.view(20, d("5"));
    }
    let per_view = t2.elapsed() / n;
    println!("ORDERPFAD: {per:?} pro Order (Vorschau + Risiko + Signatur), Orderbuch-Sicht: {per_view:?}");
}

#[tokio::test]
#[ignore]
async fn live_universe_complete() {
    use crate::exchange::Exchange;
    use crate::network::Network;
    use crate::types::MarketKind;
    let _ = rustls::crypto::ring::default_provider().install_default();
    for net in [Network::Mainnet, Network::Testnet] {
        let hl = crate::hl::Hyperliquid::new(net);
        let u = hl.load_universe().await.expect("Universum");
        let raw_dexs = hl.info.info("perpDexs").await.unwrap();
        let mut raw_perps = 0usize;
        for d in raw_dexs.as_array().unwrap() {
            let dex = d.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let m = hl.info.post(serde_json::json!({ "type": "meta", "dex": dex }), 0).await.unwrap();
            raw_perps += m["universe"].as_array().map(|a| a.len()).unwrap_or(0);
        }
        let raw_spot = hl.info.info("spotMeta").await.unwrap()["universe"].as_array().map(|a| a.len()).unwrap_or(0);
        let perps = u.markets.iter().filter(|m| m.kind == MarketKind::Perp).count();
        let spot = u.markets.iter().filter(|m| m.kind == MarketKind::Spot).count();
        let outcomes = u.markets.iter().filter(|m| m.kind == MarketKind::Outcome).count();
        let live = u.markets.iter().filter(|m| !m.delisted && m.kind == MarketKind::Perp).count();
        println!(
            "{}: DEXs {} | Perps {perps}/{raw_perps} (aktiv {live}) | Spot {spot}/{raw_spot} | Outcomes {outcomes}",
            net.as_str(),
            u.perp_dexs.len()
        );
        assert_eq!(perps, raw_perps, "Perps fehlen");
        assert_eq!(spot, raw_spot, "Spot-Paare fehlen");
    }
}

#[tokio::test]
#[ignore]
async fn live_arbitrum_rpc_read_only() {
    use crate::network::Network;
    let _ = rustls::crypto::ring::default_provider().install_default();
    let hl = crate::hl::Hyperliquid::new(Network::Mainnet);
    let rpc = crate::arbitrum::Rpc::new(Network::Mainnet, hl.info.http().clone());
    let dep = crate::trading::user_actions::deposit_tx(Network::Mainnet, rust_decimal_macros::dec!(5)).unwrap();
    assert_eq!(rpc.chain_id().await.unwrap(), 42161);
    let base = rpc.base_fee().await.unwrap();
    let prio = rpc.priority_fee().await;
    let bridge = "0x2df1c51e09aecf9cacb7bc98cb1742757f163df7";
    let held = rpc.token_balance(&dep.to, bridge).await.unwrap();
    let gas = rpc.estimate_gas(bridge, &dep.to, &dep.data).await;
    println!("Arbitrum: baseFee {base} wei, prio {prio} wei, Bridge hält {} USDC, Gas-Schätzung {gas:?}", held / 1_000_000);
    assert!(held > 0);
}

#[test]
fn tpsl_outcome_and_reward_risk() {
    use crate::trading::preview::{outcome, reward_risk};
    let (tp, tp_roe) = outcome(d("50000"), d("52000"), d("0.01"), Some(d("50")));
    assert_eq!((tp, tp_roe), (d("20.00"), Some(d("40.00"))));
    let (sl, _) = outcome(d("50000"), d("49000"), d("0.01"), None);
    assert_eq!(sl, d("-10.00"));
    let (short_tp, _) = outcome(d("50000"), d("48000"), d("-0.01"), None);
    assert_eq!(short_tp, d("20.00"));
    assert_eq!(reward_risk(Some(tp), Some(sl)), Some(d("2")));
    assert_eq!(reward_risk(Some(tp), None), None);
}

#[test]
fn multiple_take_profits_split_the_position() {
    use crate::trading::preview::{level_previews, levels_total, multi_tps, single_tp, split_tps};
    use crate::types::TpLevel;
    let m = market(MarketKind::Perp, 4);
    let lv = |px: &str, pct: &str| TpLevel { px: d(px), pct: d(pct) };
    let levels = vec![lv("59000", "50"), lv("57000", "30"), lv("58000", "20")];
    assert!(multi_tps(Some(&levels)).is_some());
    assert_eq!(single_tp(None, Some(&[lv("57000", "100")])), Some(d("57000")));
    assert!(multi_tps(Some(&[lv("57000", "100")])).is_none());
    let (legs, errors) = split_tps(&m, &levels, d("0.0333"), true);
    assert!(errors.is_empty());
    let px: Vec<Decimal> = legs.iter().map(|l| l.px).collect();
    assert_eq!(px, vec![d("57000"), d("58000"), d("59000")]);
    let sizes: Vec<Decimal> = legs.iter().map(|l| l.sz).collect();
    assert_eq!(sizes, vec![d("0.0099"), d("0.0066"), d("0.0168")]);
    assert_eq!(sizes.iter().copied().sum::<Decimal>(), d("0.0333"));
    let (short, _) = split_tps(&m, &levels, d("0.02"), false);
    assert_eq!(short.first().map(|l| l.px), Some(d("59000")));
    let pv = level_previews(&legs, d("55000"), true, None);
    let (total, _) = levels_total(&pv);
    assert_eq!(total, Some(d("19.80") + d("19.80") + d("67.20")));
    let (_, too_much) = split_tps(&m, &[lv("57000", "70"), lv("58000", "40")], d("1"), true);
    assert_eq!(too_much.len(), 1);
    let (_, tiny) = split_tps(&m, &[lv("57000", "1"), lv("58000", "99")], d("0.001"), true);
    assert_eq!(tiny.len(), 1);
}
