use crate::tr;
use super::parse;
use crate::hl::ws::WsEvent;
use crate::hl::Hyperliquid;
use crate::hub::Hub;
use crate::market::universe::UniverseService;
use crate::types::{AccountSnapshot, AccountSummary, AppEvent, DexMargin, Fill, OpenOrder, Position};
use parking_lot::RwLock;
use rust_decimal::Decimal;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;

const MAX_FILLS: usize = 500;
const MAX_FUNDINGS: usize = 300;

fn summarize(s: &mut AccountSnapshot) {
    let perp: Decimal = s.margins.iter().map(|m| m.account_value).sum();
    let spot: Decimal = s.balances.iter().filter_map(|b| b.usd_value).sum();
    let used: Decimal = s.margins.iter().map(|m| m.margin_used).sum();
    let upnl: Decimal = s.positions.iter().map(|p| p.unrealized_pnl).sum();
    let first = s.margins.iter().find(|m| m.dex.is_empty());
    let pct = |a: Decimal, b: Decimal| if b.is_zero() { None } else { Some((a / b * Decimal::ONE_HUNDRED).round_dp(2)) };
    s.summary = AccountSummary {
        perp_value: perp.round_dp(2),
        spot_value: spot.round_dp(2),
        total_value: (perp + spot).round_dp(2),
        margin_used: used.round_dp(2),
        withdrawable: first.map(|m| m.withdrawable).unwrap_or_default(),
        unrealized_pnl: upnl.round_dp(2),
        margin_ratio_pct: first.and_then(|m| pct(m.maintenance, m.cross_account_value)),
        margin_usage_pct: pct(used, perp),
    };
}

fn attach_tpsl(positions: &mut [Position], orders: &[OpenOrder]) {
    for p in positions.iter_mut() {
        p.tp = None;
        p.sl = None;
        p.tp_pnl = None;
        p.sl_pnl = None;
        p.tps.clear();
        for o in orders.iter().filter(|o| o.coin == p.coin && o.is_trigger && o.reduce_only) {
            let closes = o.is_buy != p.is_long;
            if !closes {
                continue;
            }
            let t = o.order_type.to_lowercase();
            if t.contains("take profit") {
                if let Some(px) = o.trigger_px {
                    let sz = if o.is_position_tpsl || o.sz.is_zero() { p.size } else { o.sz.min(p.size) };
                    let pnl = p.entry_px.map(|e| crate::trading::preview::outcome(e, px, if p.is_long { sz } else { -sz }, None).0);
                    let pct = if p.size.is_zero() { Decimal::ZERO } else { (sz / p.size * Decimal::ONE_HUNDRED).round_dp(0) };
                    p.tps.push(crate::types::PositionTp { oid: o.oid, px, sz, pct, pnl });
                }
            } else if t.contains("stop") {
                p.sl = o.trigger_px;
            }
        }
        let long = p.is_long;
        p.tps.sort_by(|a, b| if long { a.px.cmp(&b.px) } else { b.px.cmp(&a.px) });
        let covered: Decimal = p.tps.iter().map(|x| x.sz).sum();
        if p.tps.len() > 1 && covered == p.size {
            let others: Decimal = p.tps.iter().rev().skip(1).map(|x| x.pct).sum();
            if let Some(last) = p.tps.last_mut() {
                last.pct = Decimal::ONE_HUNDRED - others;
            }
        }
        p.tp = p.tps.first().map(|x| x.px);
        if !p.tps.is_empty() {
            p.tp_pnl = Some(p.tps.iter().filter_map(|x| x.pnl).sum());
        }
        if let Some(entry) = p.entry_px {
            p.sl_pnl = p.sl.map(|x| crate::trading::preview::outcome(entry, x, p.szi, None).0);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn spawn(
    hl: Arc<Hyperliquid>,
    uni: Arc<UniverseService>,
    user: String,
    snap: Arc<RwLock<AccountSnapshot>>,
    hub: Arc<Hub>,
    mut coin_rx: watch::Receiver<Option<String>>,
    app: Option<tauri::AppHandle>,
    db: Arc<crate::db::Db>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let ws = &hl.ws;
        let mut chs = ws.subscribe(json!({ "type": "allDexsClearinghouseState", "user": user }));
        let mut spot = ws.subscribe(json!({ "type": "spotState", "user": user }));
        let mut fills = ws.subscribe(json!({ "type": "userFills", "user": user }));
        let mut fundings = ws.subscribe(json!({ "type": "userFundings", "user": user }));
        let mut orders_ev = ws.subscribe(json!({ "type": "orderUpdates", "user": user }));
        let mut twaps = ws.subscribe(json!({ "type": "twapStates", "user": user, "dex": "" }));
        let mut perp_positions: Vec<(String, Vec<Position>)> = Vec::new();
        let mut margins: Vec<DexMargin> = Vec::new();
        let mut seen_fills: HashSet<(u64, i64)> = HashSet::new();
        let mut dirty = true;
        let mut refresh_orders = true;
        let mut flush = tokio::time::interval(Duration::from_millis(100));
        let mut order_timer = tokio::time::interval(Duration::from_secs(15));
        let mut order_debounce: Option<tokio::time::Instant> = Some(tokio::time::Instant::now());

        let set_asset = |coin: &Option<String>| -> Option<crate::hl::ws::Subscription> {
            let c = coin.clone()?;
            let m = uni.market_by_coin(&c)?;
            (m.kind == crate::types::MarketKind::Perp)
                .then(|| ws.subscribe(json!({ "type": "activeAssetData", "user": user, "coin": c })))
        };
        if let Ok(v) = hl.info.post(json!({ "type": "userFees", "user": user }), 0).await {
            let dd = |k: &str| v.get(k).and_then(crate::hl::wire::dec).unwrap_or_default();
            let vol: Decimal = v
                .get("dailyUserVlm")
                .and_then(|a| a.as_array())
                .map(|a| {
                    a.iter().rev().take(14).map(|e| {
                        e.get("userCross").and_then(crate::hl::wire::dec).unwrap_or_default()
                            + e.get("userAdd").and_then(crate::hl::wire::dec).unwrap_or_default()
                    }).sum()
                })
                .unwrap_or_default();
            snap.write().fees = Some(crate::types::FeeRates {
                taker: dd("userCrossRate"),
                maker: dd("userAddRate"),
                spot_taker: dd("userSpotCrossRate"),
                spot_maker: dd("userSpotAddRate"),
                volume_14d: vol.round_dp(2),
            });
        }
        let initial = coin_rx.borrow().clone();
        let mut asset_sub = set_asset(&initial);

        loop {
            tokio::select! {
                _ = flush.tick() => {
                    if let Some(at) = order_debounce {
                        if tokio::time::Instant::now() >= at { order_debounce = None; refresh_orders = true; }
                    }
                    if refresh_orders {
                        refresh_orders = false;
                        let mut dexs: BTreeSet<String> = BTreeSet::new();
                        dexs.insert(String::new());
                        for (d, ps) in &perp_positions { if !ps.is_empty() { dexs.insert(d.clone()); } }
                        let active_coin = coin_rx.borrow().clone();
                        if let Some(m) = active_coin.and_then(|c| uni.market_by_coin(&c)) { dexs.insert(m.dex); }
                        let mut all = Vec::new();
                        for d in dexs {
                            match hl.info.post(json!({ "type": "frontendOpenOrders", "user": user, "dex": d }), 0).await {
                                Ok(v) => all.extend(v.as_array().into_iter().flatten().filter_map(|o| parse::open_order(o, &uni))),
                                Err(e) => tracing::warn!(error = %e, "Offene Orders nicht ladbar"),
                            }
                        }
                        all.sort_by_key(|x| std::cmp::Reverse(x.timestamp));
                        snap.write().open_orders = all;
                        dirty = true;
                    }
                    if dirty {
                        dirty = false;
                        let mut s = snap.write();
                        s.positions = perp_positions.iter().flat_map(|(_, p)| p.clone()).collect();
                        s.margins = margins.clone();
                        let orders = s.open_orders.clone();
                        attach_tpsl(&mut s.positions, &orders);
                        summarize(&mut s);
                        let out = s.clone();
                        drop(s);
                        hub.emit(AppEvent::Account(Box::new(out)));
                    }
                }
                _ = order_timer.tick() => { refresh_orders = true; }
                changed = coin_rx.changed() => {
                    if changed.is_err() { return; }
                    drop(asset_sub.take());
                    snap.write().asset = None;
                    let c = coin_rx.borrow().clone();
                    asset_sub = set_asset(&c);
                    refresh_orders = true;
                }
                ev = chs.rx.recv() => {
                    let Some(WsEvent::Data(d)) = ev else { if ev.is_none() { return } else { continue } };
                    perp_positions.clear();
                    margins.clear();
                    for pair in d.get("clearinghouseStates").and_then(|c| c.as_array()).into_iter().flatten() {
                        let (Some(dex), Some(inner)) = (pair.get(0).and_then(|x| x.as_str()), pair.get(1)) else { continue };
                        let (m, ps) = parse::clearinghouse(dex, inner, &uni);
                        if !m.account_value.is_zero() || !ps.is_empty() || dex.is_empty() { margins.push(m); }
                        perp_positions.push((dex.to_string(), ps));
                    }
                    let mut s = snap.write();
                    s.loading = false;
                    s.error = None;
                    dirty = true;
                }
                ev = spot.rx.recv() => {
                    let Some(WsEvent::Data(d)) = ev else { if ev.is_none() { return } else { continue } };
                    if let Some(st) = d.get("spotState") {
                        snap.write().balances = parse::balances(st, &uni);
                        dirty = true;
                    }
                }
                ev = fills.rx.recv() => {
                    let Some(WsEvent::Data(d)) = ev else { if ev.is_none() { return } else { continue } };
                    let is_snapshot = d.get("isSnapshot").and_then(|b| b.as_bool()).unwrap_or(false);
                    let mut fresh: Vec<Fill> = Vec::new();
                    for f in d.get("fills").and_then(|f| f.as_array()).into_iter().flatten() {
                        if let Some(fl) = parse::fill(f, &uni) {
                            if seen_fills.insert((fl.tid, fl.time)) { fresh.push(fl); }
                        }
                    }
                    if fresh.is_empty() { continue; }
                    fresh.sort_by_key(|x| std::cmp::Reverse(x.time));
                    if let Some(j) = crate::journal::get() {
                        let orders = snap.read().open_orders.clone();
                        j.on_fills(hl.clone(), &user, &fresh, &orders);
                    }
                    crate::report::on_fills(hl.network(), &user, &fresh, &uni);
                    {
                        let mut s = snap.write();
                        let mut all = fresh.clone();
                        all.append(&mut s.fills);
                        all.truncate(MAX_FILLS);
                        s.fills = all;
                    }
                    if !is_snapshot {
                        let settings: crate::types::Settings = db.get("settings").ok().flatten().unwrap_or_default();
                        if settings.fill_notify {
                            if let (Some(app), Some(f)) = (app.as_ref(), fresh.first()) {
                                let body = format!("{} {} {} @ {}", if f.is_buy { tr!("Kauf") } else { tr!("Verkauf") }, f.sz, f.coin, f.px);
                                crate::notify::send(app, &tr!("Order ausgeführt"), &body);
                            }
                        }
                        hub.emit(AppEvent::Fills(fresh));
                        order_debounce = Some(tokio::time::Instant::now() + Duration::from_millis(250));
                    }
                    dirty = true;
                }
                ev = fundings.rx.recv() => {
                    let Some(WsEvent::Data(d)) = ev else { if ev.is_none() { return } else { continue } };
                    let list: Vec<_> = d.get("fundings").and_then(|f| f.as_array()).into_iter().flatten().filter_map(parse::funding).collect();
                    if list.is_empty() { continue; }
                    let mut s = snap.write();
                    let mut all = list;
                    all.append(&mut s.fundings);
                    all.sort_by_key(|x| std::cmp::Reverse(x.time));
                    all.dedup_by(|a, b| a.time == b.time && a.coin == b.coin);
                    all.truncate(MAX_FUNDINGS);
                    s.fundings = all;
                    dirty = true;
                }
                ev = twaps.rx.recv() => {
                    let Some(WsEvent::Data(d)) = ev else { if ev.is_none() { return } else { continue } };
                    let list = d.get("states").and_then(|s| s.as_array()).into_iter().flatten().filter_map(|pair| {
                        let id = pair.get(0)?.as_u64()?;
                        let st = pair.get(1)?;
                        let coin = st.get("coin")?.as_str()?.to_string();
                        let num = |k: &str| st.get(k).and_then(crate::hl::wire::dec).unwrap_or_default();
                        Some(crate::types::TwapView {
                            twap_id: id,
                            market_id: uni.market_by_coin(&coin).map(|m| m.id).unwrap_or_default(),
                            is_buy: st.get("side").and_then(|x| x.as_str()) == Some("B"),
                            sz: num("sz"),
                            executed_sz: num("executedSz"),
                            executed_ntl: num("executedNtl"),
                            minutes: st.get("minutes").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
                            reduce_only: st.get("reduceOnly").and_then(|x| x.as_bool()).unwrap_or(false),
                            randomize: st.get("randomize").and_then(|x| x.as_bool()).unwrap_or(false),
                            started: st.get("timestamp").and_then(|x| x.as_i64()).unwrap_or(0),
                            coin,
                        })
                    }).collect();
                    snap.write().twaps = list;
                    dirty = true;
                }
                ev = orders_ev.rx.recv() => {
                    if ev.is_none() { return; }
                    order_debounce = Some(tokio::time::Instant::now() + Duration::from_millis(250));
                }
                ev = async { match asset_sub.as_mut() { Some(s) => s.rx.recv().await, None => std::future::pending().await } } => {
                    if let Some(WsEvent::Data(d)) = ev {
                        let want = coin_rx.borrow().clone();
                        if d.get("coin").and_then(|c| c.as_str()) == want.as_deref() {
                            snap.write().asset = parse::active_asset(&d);
                            dirty = true;
                        }
                    }
                }
            }
        }
    })
}

pub async fn order_history(hl: &Hyperliquid, uni: &UniverseService, user: &str) -> crate::error::Result<Vec<crate::types::HistoricOrder>> {
    let v: Value = hl.info.post(json!({ "type": "historicalOrders", "user": user }), 40).await?;
    Ok(v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|h| {
            Some(crate::types::HistoricOrder {
                order: parse::open_order(h.get("order")?, uni)?,
                status: h.get("status")?.as_str()?.to_string(),
                status_time: h.get("statusTimestamp").and_then(|t| t.as_i64()).unwrap_or(0),
            })
        })
        .collect())
}
