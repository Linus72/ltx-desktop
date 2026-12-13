use crate::tr;
use super::preview::{self, slippage_px, Inputs};
use super::{guard, rules};
use crate::types::TradeIntent;
use super::risk::{self, Check};
use crate::account::AccountManager;
use crate::error::{AppError, Result};
use crate::hl::signing;
use crate::hl::Hyperliquid;
use crate::market::book::OrderBook;
use crate::market::rounding::{round_px, round_sz, to_wire};
use crate::market::universe::UniverseService;
use crate::types::{
    AccountSnapshot, Market, MarketKind, OpenOrder, OrderDraft, OrderKind, OrderPreview, OrderResult, OrderStatusView,
    Position, Settings, Side, Tif, TpLevel,
};
use rust_decimal::prelude::*;
use rust_decimal_macros::dec;
use serde_json::{json, Value};

const TRIGGER_SLIPPAGE_PCT: Decimal = dec!(10);

pub struct Env<'a> {
    pub hl: &'a Hyperliquid,
    pub uni: &'a UniverseService,
    pub acc: &'a AccountManager,
    pub settings: &'a Settings,
    pub book: Option<&'a OrderBook>,
}

impl<'a> Env<'a> {
    fn snapshot(&self) -> AccountSnapshot {
        self.acc.snapshot.read().clone()
    }

    fn guard(&self) -> Option<(std::sync::Arc<guard::RiskEngine>, crate::network::Network, String)> {
        Some((guard::engine()?, self.hl.network(), self.acc.active()?.user))
    }
}

fn entry_and_size(d: &OrderDraft, p: &OrderPreview, mark: Option<Decimal>) -> (Decimal, Decimal) {
    if d.kind == OrderKind::Scale {
        let sz: Decimal = p.legs.iter().map(|l| l.sz).sum();
        let px = if sz.is_zero() { Decimal::ZERO } else { p.legs.iter().map(|l| l.px * l.sz).sum::<Decimal>() / sz };
        return (px, sz);
    }
    (p.px.or(p.trigger_px).or(p.est_px).or(mark).unwrap_or_default(), p.sz.unwrap_or_default())
}

fn tif_str(t: Tif) -> &'static str {
    match t {
        Tif::Gtc => "Gtc",
        Tif::Ioc => "Ioc",
        Tif::Alo => "Alo",
    }
}

fn wire(asset: u32, is_buy: bool, px: Decimal, sz: Decimal, reduce_only: bool, t: Value) -> Value {
    json!({ "a": asset, "b": is_buy, "p": to_wire(px), "s": to_wire(sz), "r": reduce_only, "t": t })
}

fn limit_t(tif: Tif) -> Value {
    json!({ "limit": { "tif": tif_str(tif) } })
}

fn trigger_t(is_market: bool, trigger_px: Decimal, tp: bool) -> Value {
    json!({ "trigger": { "isMarket": is_market, "triggerPx": to_wire(trigger_px), "tpsl": if tp { "tp" } else { "sl" } } })
}

fn trigger_worst_px(m: &Market, trigger: Decimal, is_buy: bool) -> Decimal {
    slippage_px(m, trigger, is_buy, TRIGGER_SLIPPAGE_PCT)
}

pub fn inputs<'a>(env: &'a Env<'a>, m: &'a Market, side: Side, snap: &'a AccountSnapshot) -> Inputs<'a> {
    let mark = env.uni.ctx(&m.id).and_then(|c| c.mark_px.or(c.mid_px));
    let asset = snap.asset.as_ref().filter(|a| a.coin == m.coin);
    let idx = if side.is_buy() { 0 } else { 1 };
    let available_base = match m.kind {
        MarketKind::Perp => asset.map(|a| a.max_trade_szs[idx]),
        MarketKind::Outcome => None,
        MarketKind::Spot => {
            let bal = |coin: &str| snap.balances.iter().find(|b| b.coin == coin).map(|b| b.available);
            if side.is_buy() {
                match (bal(&m.quote), mark) {
                    (Some(q), Some(px)) if !px.is_zero() => Some(q / px),
                    _ => None,
                }
            } else {
                bal(&m.base)
            }
        }
    };
    let fees = snap.fees.as_ref().map(|f| match m.kind {
        MarketKind::Perp => (f.taker, f.maker),
        MarketKind::Spot | MarketKind::Outcome => (f.spot_taker, f.spot_maker),
    });
    let first = snap.margins.iter().find(|x| x.dex == m.dex);
    Inputs {
        market: m,
        mark,
        book: env.book,
        slippage_pct: env.settings.slippage_pct,
        available_base,
        leverage: asset.map(|a| a.leverage).or(Some(1)),
        is_cross: asset.map(|a| a.is_cross).unwrap_or(m.margin_rule == crate::types::MarginRule::Normal),
        fees: fees.or(Some(match m.kind {
            MarketKind::Perp => (dec!(0.00045), dec!(0.00015)),
            MarketKind::Spot | MarketKind::Outcome => (dec!(0.0007), dec!(0.0004)),
        })),
        cross_free: first.map(|f| f.cross_account_value - f.maintenance),
        limits: Some(&env.settings.risk),
        position: snap.positions.iter().find(|p| p.market_id == m.id),
        stop_mode: if crate::license::active() { env.settings.pro.stop_mode } else { crate::types::StopMode::Exchange },
        pro: Some(&env.settings.pro),
        one_r: guard::engine().map(|g| g.rules()).filter(|r| r.fixed_risk).map(|r| r.risk_usd),
    }
}

fn build(m: &Market, d: &OrderDraft, p: &OrderPreview) -> Result<(Vec<Value>, &'static str)> {
    let is_buy = d.side.is_buy();
    let a = m.asset_id;
    let sz = p.sz.ok_or_else(|| AppError::Invalid(tr!("Größe fehlt")))?;
    let need = |x: Option<Decimal>, what: &'static str| x.ok_or_else(|| AppError::Invalid(tr!("{} fehlt", crate::i18n::text(what))));
    let mut orders = Vec::new();
    match d.kind {
        OrderKind::Market => orders.push(wire(a, is_buy, need(p.px, "Preis")?, sz, d.reduce_only, limit_t(Tif::Ioc))),
        OrderKind::Limit => orders.push(wire(a, is_buy, need(p.px, "Preis")?, sz, d.reduce_only, limit_t(d.tif))),
        OrderKind::StopMarket | OrderKind::TakeMarket => {
            let tp = d.kind == OrderKind::TakeMarket;
            let trig = need(p.trigger_px, "Trigger-Preis")?;
            orders.push(wire(a, is_buy, trigger_worst_px(m, trig, is_buy), sz, d.reduce_only, trigger_t(true, trig, tp)));
        }
        OrderKind::StopLimit | OrderKind::TakeLimit => {
            let tp = d.kind == OrderKind::TakeLimit;
            let trig = need(p.trigger_px, "Trigger-Preis")?;
            orders.push(wire(a, is_buy, need(p.px, "Preis")?, sz, d.reduce_only, trigger_t(false, trig, tp)));
        }
        OrderKind::Scale => {
            for l in &p.legs {
                orders.push(wire(a, is_buy, l.px, l.sz, d.reduce_only, limit_t(Tif::Gtc)));
            }
            return Ok((orders, "na"));
        }
        OrderKind::Twap => return Err(AppError::Invalid(tr!("TWAP wird separat gesendet"))),
    }
    let mut grouping = "na";
    let stealth = p.stop_mode == crate::types::StopMode::Stealth;
    let bracket = d.targets.as_ref().map(|t| !t.is_empty()).unwrap_or(false);
    if m.kind == MarketKind::Perp && !stealth && !d.kind.is_trigger() && (p.tp.is_some() || p.sl.is_some()) {
        grouping = "normalTpsl";
        if let Some(tp) = p.tp.filter(|_| !bracket) {
            orders.push(wire(a, !is_buy, trigger_worst_px(m, tp, !is_buy), sz, true, trigger_t(true, tp, true)));
        }
        if let Some(sl) = p.sl {
            orders.push(wire(a, !is_buy, trigger_worst_px(m, sl, !is_buy), sz, true, trigger_t(true, sl, false)));
        }
    }
    Ok((orders, grouping))
}

pub struct Sent {
    pub resp: Value,
    pub started: std::time::Instant,
    pub sent_at: std::time::Instant,
    pub exchange_ms: u64,
    pub via_ws: bool,
}

pub async fn send_l1(hl: &Hyperliquid, acc: &AccountManager, action: Value) -> Result<Sent> {
    let started = std::time::Instant::now();
    if hl.network().is_mainnet() && !crate::network::mainnet_unlocked() {
        return Err(AppError::NotPermitted(tr!("Mainnet ist noch nicht freigeschaltet")));
    }
    let (signer, vault, nonces, _) = acc.trading_ctx()?;
    let nonce = nonces.next();
    let sig = signing::sign_l1(&signer, hl.network(), &action, nonce, vault.as_deref(), None)?;
    let sent_at = std::time::Instant::now();
    let (resp, via_ws) = hl.api.post_fast(&hl.ws, &action, nonce, &sig, vault.as_deref()).await?;
    let exchange_ms = sent_at.elapsed().as_millis() as u64;
    tracing::debug!(core_us = (sent_at - started).as_micros() as u64, exchange_ms, via_ws, "Aktion gesendet");
    Ok(Sent { resp, started, sent_at, exchange_ms, via_ws })
}

fn parse_statuses(sent: &Sent) -> OrderResult {
    let resp = &sent.resp;
    let data = resp.get("data");
    let list: Vec<Value> = match data.and_then(|d| d.get("statuses")).and_then(|s| s.as_array()) {
        Some(a) => a.clone(),
        None => data.and_then(|d| d.get("status")).cloned().into_iter().collect(),
    };
    let mut statuses = Vec::new();
    for s in &list {
        let v = if let Some(r) = s.get("resting") {
            OrderStatusView::Resting { oid: r.get("oid").and_then(|o| o.as_u64()).unwrap_or(0) }
        } else if let Some(f) = s.get("filled") {
            OrderStatusView::Filled {
                oid: f.get("oid").and_then(|o| o.as_u64()).unwrap_or(0),
                total_sz: f.get("totalSz").and_then(crate::hl::wire::dec).unwrap_or_default(),
                avg_px: f.get("avgPx").and_then(crate::hl::wire::dec).unwrap_or_default(),
            }
        } else if let Some(e) = s.get("error").and_then(|e| e.as_str()) {
            OrderStatusView::Error { message: crate::hl::exchange_api::humanize(e) }
        } else if let Some(r) = s.get("running") {
            OrderStatusView::Resting { oid: r.get("twapId").and_then(|o| o.as_u64()).unwrap_or(0) }
        } else {
            OrderStatusView::Waiting { what: s.as_str().unwrap_or("ok").to_string() }
        };
        statuses.push(v);
    }
    let errors: Vec<String> = statuses
        .iter()
        .filter_map(|s| match s {
            OrderStatusView::Error { message } => Some(message.clone()),
            _ => None,
        })
        .collect();
    let ok = errors.is_empty();
    let message = if ok {
        let filled = statuses.iter().filter(|s| matches!(s, OrderStatusView::Filled { .. })).count();
        let resting = statuses.iter().filter(|s| matches!(s, OrderStatusView::Resting { .. })).count();
        match (filled, resting) {
            (0, 0) => tr!("Gesendet"),
            (f, 0) => tr!("{} ausgeführt", f),
            (0, r) => tr!("{} im Buch", r),
            (f, r) => tr!("{} ausgeführt, {} im Buch", f, r),
        }
    } else {
        errors.join("; ")
    };
    OrderResult {
        statuses,
        ok,
        message,
        core_us: (sent.sent_at - sent.started).as_micros() as u64,
        exchange_ms: sent.exchange_ms,
        via_ws: sent.via_ws,
    }
}

pub struct PendingTps {
    pub oid: u64,
    pub market_id: String,
    pub is_long: bool,
    pub levels: Vec<TpLevel>,
    pub net: crate::network::Network,
    pub user: String,
}

async fn wait_position(env: &Env<'_>, market_id: &str, is_long: bool) -> Option<Position> {
    for _ in 0..50 {
        if let Some(p) = env.snapshot().positions.into_iter().find(|p| p.market_id == market_id && p.is_long == is_long) {
            return Some(p);
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    None
}

pub async fn send_tp_levels(env: &Env<'_>, m: &Market, is_long: bool, total: Decimal, levels: &[TpLevel]) -> Result<OrderResult> {
    let (legs, errors) = preview::split_tps(m, levels, total, is_long);
    if let Some(e) = errors.first() {
        return Err(AppError::Invalid(e.clone()));
    }
    let mark = env.uni.ctx(&m.id).and_then(|c| c.mark_px);
    if let Some(mk) = mark {
        if let Some(l) = legs.iter().find(|l| preview::wrong_side(l.px, mk, is_long)) {
            return Err(AppError::Invalid(tr!("TP bei {} liegt auf der falschen Seite des Mark-Preises", l.px)));
        }
    }
    let pos = wait_position(env, &m.id, is_long)
        .await
        .ok_or_else(|| AppError::Invalid(tr!("Position ist noch nicht sichtbar. Setze die TPs bitte unter Positionen.")))?;
    let is_buy = !is_long;
    let ctx = risk::Context { limits: &env.settings.risk, market: m, mark, position: Some(&pos), leverage: None, closing: true, emergency: None };
    let checks: Vec<Check> = legs
        .iter()
        .map(|l| Check { is_buy, px: l.px, sz: l.sz, reduce_only: true, is_trigger: true, is_market: true })
        .collect();
    risk::check(&ctx, &checks)?;
    let orders: Vec<Value> = legs
        .iter()
        .map(|l| wire(m.asset_id, is_buy, trigger_worst_px(m, l.px, is_buy), l.sz, true, trigger_t(true, l.px, true)))
        .collect();
    let action = json!({ "type": "order", "orders": orders, "grouping": "na" });
    parse_statuses_send(env, m, action, "TP").await
}

struct Checked {
    m: Market,
    p: OrderPreview,
    intent: rules::Intent,
    emergency: Option<risk::Emergency>,
    tilt: Vec<String>,
}

fn checked(env: &Env<'_>, d: &OrderDraft, slice: Option<Option<Decimal>>) -> Result<Checked> {
    let m = env.uni.market(&d.market_id).ok_or_else(|| AppError::UnknownMarket(d.market_id.clone()))?;
    let snap = env.snapshot();
    let i = inputs(env, &m, d.side, &snap);
    let p = preview::build(d, &i);
    if let Some(e) = p.errors.first() {
        return Err(AppError::Invalid(e.clone()));
    }
    let emergency = if slice.is_some() { None } else { preview::emergency_for(d, &p, &i) };
    let pos = i.position;
    let (entry, size) = entry_and_size(d, &p, i.mark);
    let spot_sell = m.kind == MarketKind::Spot && !d.side.is_buy();
    let reduce_only = d.reduce_only || spot_sell || pos.map(|ps| ps.is_long != d.side.is_buy() && size <= ps.size).unwrap_or(false);
    let ctx = risk::Context {
        limits: &env.settings.risk,
        market: &m,
        mark: i.mark,
        position: i.position,
        leverage: i.leverage,
        closing: slice.is_some() && d.reduce_only,
        emergency: emergency.clone(),
    };
    risk::check(&ctx, &risk::to_checks(d, &p))?;
    let intent = rules::Intent {
        reduce_only,
        perp: m.kind == MarketKind::Perp,
        is_buy: d.side.is_buy(),
        entry,
        stop: match slice {
            Some(stop) => stop,
            None => p.sl.or(d.sl),
        },
        size,
        leverage: i.leverage,
        margin: p.margin,
        free_margin: if i.is_cross { i.cross_free } else { None },
        adds_to_position: pos.map(|ps| ps.is_long == d.side.is_buy()).unwrap_or(false),
        twap: d.kind == OrderKind::Twap,
        stealth: slice.is_none() && p.stop_mode == crate::types::StopMode::Stealth,
        emergency: emergency.as_ref().map(|e| e.px),
        market_id: m.id.clone(),
        coin: m.coin.clone(),
    };
    let tilt = match env.guard() {
        Some((g, net, user)) => g.check_order(net, &user, &snap, &intent)?,
        None => vec![],
    };
    Ok(Checked { m, p, intent, emergency, tilt })
}

pub fn preview_only(env: &Env<'_>, d: &OrderDraft) -> Result<OrderPreview> {
    let m = env.uni.market(&d.market_id).ok_or_else(|| AppError::UnknownMarket(d.market_id.clone()))?;
    let snap = env.snapshot();
    let i = inputs(env, &m, d.side, &snap);
    Ok(preview::build(d, &i))
}

pub fn precheck(env: &Env<'_>, d: &OrderDraft) -> Result<OrderPreview> {
    checked(env, d, None).map(|c| c.p)
}

pub fn remember_intent(env: &Env<'_>, coin: &str, stop: Option<Decimal>, target: Option<Decimal>, risk_usd: Option<Decimal>, setup: Option<String>) {
    if let Some((g, net, user)) = env.guard() {
        g.after_order();
        if let Some(j) = crate::journal::get() {
            j.set_intent(net, &user, coin, TradeIntent { stop, target, risk_usd, setup, tilt: vec![], time: crate::market::universe::now_ms() });
        }
    }
}

pub async fn place(env: &Env<'_>, d: &OrderDraft) -> Result<(OrderResult, Option<PendingTps>)> {
    submit(env, d, None).await
}

pub async fn place_slice(env: &Env<'_>, d: &OrderDraft, stop: Option<Decimal>) -> Result<OrderResult> {
    submit(env, d, Some(stop)).await.map(|(r, _)| r)
}

async fn warm_corr(env: &Env<'_>, d: &OrderDraft) {
    if d.reduce_only || !guard::engine().map(|g| g.rules().corr_risk).unwrap_or(false) {
        return;
    }
    let Some(m) = env.uni.market(&d.market_id) else { return };
    let mut coins: Vec<String> = env.acc.snapshot.read().positions.iter().map(|p| p.coin.clone()).collect();
    if coins.is_empty() {
        return;
    }
    coins.push(m.coin);
    let _ = tokio::time::timeout(std::time::Duration::from_secs(3), crate::report::corr::warm(env.hl, &coins)).await;
}

async fn submit(env: &Env<'_>, d: &OrderDraft, slice: Option<Option<Decimal>>) -> Result<(OrderResult, Option<PendingTps>)> {
    warm_corr(env, d).await;
    let t0 = std::time::Instant::now();
    let Checked { m, p, intent, emergency, tilt } = checked(env, d, slice)?;
    let guard = env.guard();
    let remember = |ok: bool| {
        if !ok || intent.reduce_only || slice.is_some() {
            return;
        }
        if let Some((g, net, user)) = &guard {
            g.after_order();
            if let Some(j) = crate::journal::get() {
                j.set_intent(
                    *net,
                    user,
                    &m.coin,
                    TradeIntent {
                        stop: intent.stop,
                        target: p.tp.or(p.tp_levels.last().map(|l| l.px)),
                        risk_usd: intent.risk(),
                        setup: d.setup.clone(),
                        tilt: tilt.clone(),
                        time: crate::market::universe::now_ms(),
                    },
                );
            }
        }
    };
    if d.kind == OrderKind::Twap {
        let tw = d.twap.as_ref().ok_or_else(|| AppError::Invalid(tr!("TWAP-Parameter fehlen")))?;
        if !(5..=10080).contains(&tw.minutes) {
            return Err(AppError::Invalid(tr!("TWAP-Dauer 5 Minuten bis 7 Tage")));
        }
        let sz = p.sz.ok_or_else(|| AppError::Invalid(tr!("Größe fehlt")))?;
        let action = json!({
            "type": "twapOrder",
            "twap": { "a": m.asset_id, "b": d.side.is_buy(), "s": to_wire(sz), "r": d.reduce_only, "m": tw.minutes, "t": tw.randomize }
        });
        let sent = send_l1(env.hl, env.acc, action).await?;
        let r = OrderResult { core_us: (sent.sent_at - t0).as_micros() as u64, ..parse_statuses(&sent) };
        remember(r.ok);
        return Ok((r, None));
    }
    let multi = if slice.is_none() && m.kind == MarketKind::Perp && !d.reduce_only && matches!(d.kind, OrderKind::Market | OrderKind::Limit) {
        preview::multi_tps(d.tps.as_deref())
    } else {
        None
    };
    let (orders, grouping) = build(&m, d, &p)?;
    let action = json!({ "type": "order", "orders": orders, "grouping": grouping });
    let at = mid_now(env, &m);
    let sent_at = crate::market::universe::now_ms();
    let sent = send_l1(env.hl, env.acc, action.clone()).await?;
    let mut r = OrderResult { core_us: (sent.sent_at - t0).as_micros() as u64, ..parse_statuses(&sent) };
    record(env, &m, &action, &r, if slice.is_some() { "Algo" } else { kind_label(d.kind) }, at, sent_at);
    remember(r.ok);
    tracing::info!(market = %m.id, ok = r.ok, "Order gesendet");
    if slice.is_none() {
        crate::pro::protect::after_place(env, &m, d, &p, &intent, emergency.as_ref(), &r).await;
    }
    let mut pending = None;
    if let (true, Some(levels)) = (r.ok, multi) {
        let is_long = d.side.is_buy();
        match r.statuses.first().cloned() {
            Some(OrderStatusView::Filled { total_sz, .. }) if !total_sz.is_zero() => {
                match send_tp_levels(env, &m, is_long, total_sz, &levels).await {
                    Ok(t) if t.ok => r.message = tr!("{}, {} TPs gesetzt", r.message, levels.len()),
                    Ok(t) => {
                        r.ok = false;
                        r.message = tr!("{}, aber TPs nicht gesetzt: {}", r.message, t.message);
                    }
                    Err(e) => {
                        r.ok = false;
                        r.message = tr!("{}, aber TPs nicht gesetzt: {}", r.message, e);
                    }
                }
            }
            Some(OrderStatusView::Resting { oid }) => {
                if let Some(a) = env.acc.active() {
                    pending = Some(PendingTps { oid, market_id: m.id.clone(), is_long, levels, net: env.hl.network(), user: a.user });
                    r.message = tr!("{}. Die TPs setzt LTX, sobald die Order ausgeführt ist.", r.message);
                }
            }
            _ => {}
        }
    }
    Ok((r, pending))
}

fn guard_reduce(env: &Env<'_>, perp: bool, is_buy: bool, px: Decimal, sz: Decimal) -> Result<()> {
    let Some((g, net, user)) = env.guard() else { return Ok(()) };
    let it = rules::Intent {
        market_id: String::new(),
        coin: String::new(),
        reduce_only: true,
        perp,
        is_buy,
        entry: px,
        stop: None,
        size: sz,
        leverage: None,
        margin: None,
        free_margin: None,
        adds_to_position: false,
        twap: false,
        stealth: false,
        emergency: None,
    };
    g.check_order(net, &user, &env.snapshot(), &it).map(|_| ())
}

fn guard_open(env: &Env<'_>, m: &crate::types::Market, is_buy: bool, px: Decimal, sz: Decimal, stop: Option<Decimal>, adds: bool) -> Result<()> {
    let Some((g, net, user)) = env.guard() else { return Ok(()) };
    let it = rules::Intent {
        market_id: m.id.clone(),
        coin: m.coin.clone(),
        reduce_only: false,
        perp: m.kind == MarketKind::Perp,
        is_buy,
        entry: px,
        stop,
        size: sz,
        leverage: None,
        margin: None,
        free_margin: None,
        adds_to_position: adds,
        twap: false,
        stealth: false,
        emergency: None,
    };
    g.check_order(net, &user, &env.snapshot(), &it).map(|_| ())
}

pub fn first_oid(r: &OrderResult) -> Option<u64> {
    r.statuses.iter().find_map(|s| match s {
        OrderStatusView::Resting { oid } | OrderStatusView::Filled { oid, .. } if *oid > 0 => Some(*oid),
        _ => None,
    })
}

pub const NO_POSITION: &str = "Keine offene Position";

pub fn no_position(m: &str) -> bool {
    m == NO_POSITION || m == crate::i18n::text(NO_POSITION)
}

pub async fn place_stop(env: &Env<'_>, market_id: &str, trigger: Decimal) -> Result<OrderResult> {
    place_tpsl(env, market_id, Some(trigger), None).await
}

pub async fn place_tpsl(env: &Env<'_>, market_id: &str, sl: Option<Decimal>, tp: Option<Decimal>) -> Result<OrderResult> {
    let m = env.uni.market(market_id).ok_or_else(|| AppError::UnknownMarket(market_id.into()))?;
    let snap = env.snapshot();
    let pos = position_of(&snap, market_id)?;
    let is_buy = !pos.is_long;
    let mark = env.uni.ctx(&m.id).and_then(|c| c.mark_px);
    let ctx = risk::Context { limits: &env.settings.risk, market: &m, mark, position: Some(&pos), leverage: None, closing: true, emergency: None };
    let mut orders = Vec::new();
    for (trigger, is_tp) in [(sl, false), (tp, true)] {
        let Some(trigger) = trigger else { continue };
        let trig = round_px(&m, trigger, RoundingStrategy::MidpointNearestEven);
        if let Some(mk) = mark {
            let wrong = if is_tp == pos.is_long { trig <= mk } else { trig >= mk };
            if wrong {
                return Err(AppError::Invalid(if is_tp {
                    tr!("Ziel liegt auf der falschen Seite des Mark-Preises")
                } else {
                    tr!("Stop liegt auf der falschen Seite des Mark-Preises")
                }));
            }
        }
        let px = trigger_worst_px(&m, trig, is_buy);
        risk::check(&ctx, &[Check { is_buy, px, sz: pos.size, reduce_only: true, is_trigger: true, is_market: true }])?;
        guard_reduce(env, m.kind == MarketKind::Perp, is_buy, px, pos.size)?;
        orders.push(wire(m.asset_id, is_buy, px, pos.size, true, trigger_t(true, trig, is_tp)));
    }
    if orders.is_empty() {
        return Err(AppError::Invalid(tr!("Kein Stop und kein Ziel")));
    }
    let action = json!({ "type": "order", "orders": orders, "grouping": "positionTpsl" });
    parse_statuses_send(env, &m, action, "Stop").await
}

pub async fn place_target(env: &Env<'_>, market_id: &str, trigger: Decimal, sz: Decimal) -> Result<OrderResult> {
    let m = env.uni.market(market_id).ok_or_else(|| AppError::UnknownMarket(market_id.into()))?;
    let snap = env.snapshot();
    let pos = position_of(&snap, market_id)?;
    let is_buy = !pos.is_long;
    let sz = round_sz(&m, sz.min(pos.size));
    if sz.is_zero() {
        return Err(AppError::Invalid(tr!("Zielgröße zu klein")));
    }
    let trig = round_px(&m, trigger, RoundingStrategy::MidpointNearestEven);
    let mark = env.uni.ctx(&m.id).and_then(|c| c.mark_px);
    if let Some(mk) = mark {
        if if pos.is_long { trig <= mk } else { trig >= mk } {
            return Err(AppError::Invalid(tr!("Ziel liegt auf der falschen Seite des Mark-Preises")));
        }
    }
    let px = trigger_worst_px(&m, trig, is_buy);
    let ctx = risk::Context { limits: &env.settings.risk, market: &m, mark, position: Some(&pos), leverage: None, closing: true, emergency: None };
    risk::check(&ctx, &[Check { is_buy, px, sz, reduce_only: true, is_trigger: true, is_market: true }])?;
    guard_reduce(env, true, is_buy, px, sz)?;
    let action = json!({ "type": "order", "orders": [wire(m.asset_id, is_buy, px, sz, true, trigger_t(true, trig, true))], "grouping": "na" });
    parse_statuses_send(env, &m, action, "TP").await
}

pub enum Retrace {
    Pct(Decimal),
    Px(Decimal),
}

pub async fn place_trailing(env: &Env<'_>, market_id: &str, retrace: Retrace) -> Result<u64> {
    let m = env.uni.market(market_id).ok_or_else(|| AppError::UnknownMarket(market_id.into()))?;
    if m.kind != MarketKind::Perp {
        return Err(AppError::Invalid(tr!("Trailing-Stop nur für Perps")));
    }
    let snap = env.snapshot();
    let pos = position_of(&snap, market_id)?;
    let is_buy = !pos.is_long;
    let mark = env.uni.ctx(&m.id).and_then(|c| c.mark_px).ok_or_else(|| AppError::Invalid(tr!("Kein Mark-Preis")))?;
    let retracement = match retrace {
        Retrace::Pct(p) if p > Decimal::ZERO && p < Decimal::ONE_HUNDRED => json!({ "pct": format!("{}%", to_wire(p.round_dp(2))) }),
        Retrace::Px(x) if x > Decimal::ZERO => json!({ "px": to_wire(round_px(&m, x, RoundingStrategy::MidpointNearestEven)) }),
        _ => return Err(AppError::Invalid(tr!("Trailing-Abstand ungültig"))),
    };
    let px = trigger_worst_px(&m, mark, is_buy);
    let ctx = risk::Context { limits: &env.settings.risk, market: &m, mark: Some(mark), position: Some(&pos), leverage: None, closing: true, emergency: None };
    risk::check(&ctx, &[Check { is_buy, px, sz: pos.size, reduce_only: true, is_trigger: true, is_market: true }])?;
    guard_reduce(env, true, is_buy, px, pos.size)?;
    let action = json!({
        "type": "trailingStop",
        "asset": m.asset_id,
        "isBuy": is_buy,
        "sz": to_wire(pos.size),
        "reduceOnly": true,
        "retracement": retracement,
        "activationPx": Value::Null
    });
    let sent = send_l1(env.hl, env.acc, action).await?;
    let data = sent.resp.get("data").or_else(|| sent.resp.get("response").and_then(|r| r.get("data")));
    if let Some(e) = data.and_then(|d| d.get("error")).and_then(|e| e.as_str()) {
        return Err(AppError::Exchange(crate::hl::exchange_api::humanize(e)));
    }
    data.and_then(|d| d.get("oid")).and_then(|o| o.as_u64()).ok_or_else(|| AppError::Exchange(tr!("Trailing-Stop ohne Order-ID")))
}

pub async fn exit_ioc(env: &Env<'_>, market_id: &str, sz: Option<Decimal>, reference: Decimal, slippage_pct: Decimal) -> Result<OrderResult> {
    let m = env.uni.market(market_id).ok_or_else(|| AppError::UnknownMarket(market_id.into()))?;
    let snap = env.snapshot();
    let pos = position_of(&snap, market_id)?;
    let is_buy = !pos.is_long;
    let sz = round_sz(&m, sz.unwrap_or(pos.size).min(pos.size));
    if sz.is_zero() {
        return Err(AppError::Invalid(tr!("Größe zu klein")));
    }
    let px = slippage_px(&m, reference, is_buy, slippage_pct);
    let mark = env.uni.ctx(&m.id).and_then(|c| c.mark_px.or(c.mid_px));
    let ctx = risk::Context { limits: &env.settings.risk, market: &m, mark, position: Some(&pos), leverage: None, closing: true, emergency: None };
    risk::check(&ctx, &[Check { is_buy, px, sz, reduce_only: true, is_trigger: false, is_market: true }])?;
    guard_reduce(env, m.kind == MarketKind::Perp, is_buy, px, sz)?;
    let action = json!({ "type": "order", "orders": [wire(m.asset_id, is_buy, px, sz, true, limit_t(Tif::Ioc))], "grouping": "na" });
    parse_statuses_send(env, &m, action, "Exit").await
}

fn find_order(snap: &AccountSnapshot, oid: u64) -> Result<OpenOrder> {
    snap.open_orders.iter().find(|o| o.oid == oid).cloned().ok_or_else(|| AppError::Invalid(tr!("Order nicht gefunden")))
}

pub async fn cancel_checked(env: &Env<'_>, oids: &[u64]) -> Result<OrderResult> {
    if let Some((g, _, _)) = env.guard() {
        if g.rules().require_stop {
            let snap = env.snapshot();
            for p in &snap.positions {
                let stops: Vec<u64> = snap
                    .open_orders
                    .iter()
                    .filter(|o| o.coin == p.coin && o.is_trigger && o.is_buy != p.is_long && o.order_type.contains("Stop"))
                    .map(|o| o.oid)
                    .collect();
                if !stops.is_empty() && stops.iter().all(|s| oids.contains(s)) {
                    return Err(AppError::Risk(tr!(
                        "Stop-Loss ist Pflicht: Der letzte Stop von {} bleibt. Position schließen oder den Stop verschieben.",
                        p.coin
                    )));
                }
            }
        }
    }
    cancel(env, oids).await
}

pub async fn cancel(env: &Env<'_>, oids: &[u64]) -> Result<OrderResult> {
    let snap = env.snapshot();
    let mut cancels = Vec::new();
    for oid in oids {
        let o = find_order(&snap, *oid)?;
        let m = env.uni.market_by_coin(&o.coin).ok_or_else(|| AppError::UnknownMarket(o.coin.clone()))?;
        cancels.push(json!({ "a": m.asset_id, "o": oid }));
    }
    if cancels.is_empty() {
        return Ok(OrderResult { statuses: vec![], ok: true, message: tr!("Keine Orders"), ..Default::default() });
    }
    let r = parse_statuses(&send_l1(env.hl, env.acc, json!({ "type": "cancel", "cancels": cancels })).await?);
    Ok(OrderResult { message: if r.ok { tr!("{} storniert", oids.len()) } else { r.message.clone() }, ..r })
}

pub async fn cancel_all(env: &Env<'_>, market_id: Option<&str>) -> Result<OrderResult> {
    let snap = env.snapshot();
    let oids: Vec<u64> = snap
        .open_orders
        .iter()
        .filter(|o| market_id.map(|id| o.market_id == id).unwrap_or(true))
        .map(|o| o.oid)
        .collect();
    cancel(env, &oids).await
}

pub async fn modify(env: &Env<'_>, oid: u64, px: Option<Decimal>, trigger_px: Option<Decimal>, sz: Option<Decimal>) -> Result<OrderResult> {
    let snap = env.snapshot();
    let o = find_order(&snap, oid)?;
    let m = env.uni.market_by_coin(&o.coin).ok_or_else(|| AppError::UnknownMarket(o.coin.clone()))?;
    let current = if o.sz.is_zero() && o.reduce_only {
        snap.positions.iter().find(|p| p.market_id == m.id).map(|p| p.size).unwrap_or(o.sz)
    } else {
        o.sz
    };
    let sz = round_sz(&m, sz.unwrap_or(current));
    if sz.is_zero() {
        return Err(AppError::Invalid(tr!("Größe zu klein")));
    }
    let t = if o.is_trigger {
        let trig = round_px(&m, trigger_px.or(o.trigger_px).unwrap_or(o.limit_px), RoundingStrategy::MidpointNearestEven);
        let is_market = o.order_type.to_lowercase().contains("market");
        let tp = o.order_type.to_lowercase().contains("take");
        trigger_t(is_market, trig, tp)
    } else {
        let tif = match o.tif.as_deref() {
            Some("Alo") => Tif::Alo,
            Some("Ioc") => Tif::Ioc,
            _ => Tif::Gtc,
        };
        limit_t(tif)
    };
    let new_px = if o.is_trigger && o.order_type.to_lowercase().contains("market") {
        let trig = trigger_px.or(o.trigger_px).unwrap_or(o.limit_px);
        trigger_worst_px(&m, trig, o.is_buy)
    } else {
        round_px(&m, px.unwrap_or(o.limit_px), RoundingStrategy::MidpointNearestEven)
    };
    if o.is_trigger && o.order_type.contains("Stop") {
        if let (Some((g, net, user)), Some(old), Some(new)) = (env.guard(), o.trigger_px, trigger_px) {
            g.check_stop_move(net, &user, !o.is_buy, old, round_px(&m, new, RoundingStrategy::MidpointNearestEven))?;
        }
    }
    let mark = env.uni.ctx(&m.id).and_then(|c| c.mark_px);
    let position = snap.positions.iter().find(|p| p.market_id == m.id);
    let ctx = risk::Context { limits: &env.settings.risk, market: &m, mark, position, leverage: None, closing: false, emergency: None };
    risk::check(
        &ctx,
        &[Check { is_buy: o.is_buy, px: new_px, sz, reduce_only: o.reduce_only, is_trigger: o.is_trigger, is_market: false }],
    )?;
    if !o.reduce_only && sz > o.sz {
        let stop = snap
            .open_orders
            .iter()
            .find(|x| x.coin == o.coin && x.is_trigger && x.reduce_only && x.is_buy != o.is_buy && x.order_type.contains("Stop"))
            .and_then(|x| x.trigger_px);
        guard_open(env, &m, o.is_buy, new_px, sz - o.sz, stop, true)?;
    }
    let order = wire(m.asset_id, o.is_buy, new_px, sz, o.reduce_only, t);
    let action = json!({ "type": "batchModify", "modifies": [{ "oid": oid, "order": order }] });
    let r = parse_statuses(&send_l1(env.hl, env.acc, action).await?);
    if r.ok && o.is_trigger && o.order_type.contains("Stop") {
        if let (Some(e), Some(t)) = (crate::pro::get(), trigger_px) {
            e.on_stop_moved(&o.coin, oid, round_px(&m, t, RoundingStrategy::MidpointNearestEven));
        }
    }
    Ok(OrderResult { message: if r.ok { tr!("Order geändert") } else { r.message.clone() }, ..r })
}

pub async fn set_leverage(env: &Env<'_>, market_id: &str, leverage: u32, cross: bool) -> Result<()> {
    let m = env.uni.market(market_id).ok_or_else(|| AppError::UnknownMarket(market_id.into()))?;
    if m.kind != MarketKind::Perp {
        return Err(AppError::Invalid(tr!("Hebel nur für Perps")));
    }
    if cross && m.margin_rule != crate::types::MarginRule::Normal {
        return Err(AppError::Invalid(tr!("Dieser Markt erlaubt nur isolierte Margin")));
    }
    let max = m.max_leverage.unwrap_or(1);
    let cap = env.settings.risk.max_leverage.min(max);
    if leverage == 0 || leverage > cap {
        return Err(AppError::Risk(tr!("Hebel muss zwischen 1 und {} liegen", cap)));
    }
    let action = json!({ "type": "updateLeverage", "asset": m.asset_id, "isCross": cross, "leverage": leverage });
    send_l1(env.hl, env.acc, action).await?;
    Ok(())
}

pub async fn adjust_margin(env: &Env<'_>, market_id: &str, usd: Decimal) -> Result<()> {
    let m = env.uni.market(market_id).ok_or_else(|| AppError::UnknownMarket(market_id.into()))?;
    if usd.is_sign_negative() && m.margin_rule == crate::types::MarginRule::StrictIsolated {
        return Err(AppError::Invalid(tr!("Bei diesem Markt lässt sich Margin nicht entnehmen")));
    }
    let snap = env.snapshot();
    let pos = snap.positions.iter().find(|p| p.market_id == m.id).ok_or_else(|| AppError::Invalid(tr!("Keine Position")))?;
    if pos.is_cross {
        return Err(AppError::Invalid(tr!("Nur für isolierte Positionen")));
    }
    let ntli = (usd * dec!(1000000)).round().to_i64().ok_or_else(|| AppError::Invalid(tr!("Betrag ungültig")))?;
    let action = json!({ "type": "updateIsolatedMargin", "asset": m.asset_id, "isBuy": true, "ntli": ntli });
    send_l1(env.hl, env.acc, action).await?;
    Ok(())
}

fn position_of(snap: &AccountSnapshot, market_id: &str) -> Result<Position> {
    snap.positions.iter().find(|p| p.market_id == market_id).cloned().ok_or_else(|| AppError::Invalid(crate::i18n::text(NO_POSITION).to_string()))
}

pub fn close_size(m: &Market, size: Decimal, pct: Decimal) -> Decimal {
    let pct = pct.clamp(Decimal::ZERO, Decimal::ONE_HUNDRED);
    if pct == Decimal::ONE_HUNDRED {
        size
    } else {
        round_sz(m, size * pct / Decimal::ONE_HUNDRED)
    }
}

pub async fn close_position(env: &Env<'_>, market_id: &str, pct: Decimal, limit_px: Option<Decimal>) -> Result<OrderResult> {
    let m = env.uni.market(market_id).ok_or_else(|| AppError::UnknownMarket(market_id.into()))?;
    let snap = env.snapshot();
    let pos = position_of(&snap, market_id)?;
    let pct = pct.clamp(Decimal::ZERO, Decimal::ONE_HUNDRED);
    let sz = close_size(&m, pos.size, pct);
    if sz.is_zero() {
        return Err(AppError::Invalid(tr!("Größe zu klein")));
    }
    let is_buy = !pos.is_long;
    let mark = env.uni.ctx(&m.id).and_then(|c| c.mark_px.or(c.mid_px));
    let (px, t, is_market) = match limit_px {
        Some(lp) => (round_px(&m, lp, RoundingStrategy::MidpointNearestEven), limit_t(Tif::Gtc), false),
        None => {
            let reference = env.book.and_then(|b| b.mid()).or(mark).ok_or_else(|| AppError::Invalid(tr!("Kein Preis verfügbar")))?;
            (slippage_px(&m, reference, is_buy, env.settings.slippage_pct), limit_t(Tif::Ioc), true)
        }
    };
    let ctx = risk::Context { limits: &env.settings.risk, market: &m, mark, position: Some(&pos), leverage: None, closing: true, emergency: None };
    risk::check(&ctx, &[Check { is_buy, px, sz, reduce_only: true, is_trigger: false, is_market }])?;
    let action = json!({ "type": "order", "orders": [wire(m.asset_id, is_buy, px, sz, true, t)], "grouping": "na" });
    parse_statuses_send(env, &m, action, "Schließen").await
}

fn mid_now(env: &Env<'_>, m: &Market) -> (Option<Decimal>, Option<Decimal>) {
    let mid = env.book.and_then(|b| b.mid()).or_else(|| env.uni.ctx(&m.id).and_then(|c| c.mid_px.or(c.mark_px)));
    (mid, env.book.and_then(crate::report::spread_bps))
}

fn record(env: &Env<'_>, m: &Market, action: &Value, r: &OrderResult, label: &str, at: (Option<Decimal>, Option<Decimal>), sent_at: i64) {
    let Some(user) = env.acc.active().map(|a| a.user) else { return };
    let placed = crate::report::placed_from(action, r, label, at.0);
    if !placed.is_empty() {
        crate::report::record(env.hl.network(), &user, m, &placed, at.1, sent_at);
    }
}

fn kind_label(k: OrderKind) -> &'static str {
    match k {
        OrderKind::Market => "Market",
        OrderKind::Limit => "Limit",
        OrderKind::StopMarket => "Stop-Market",
        OrderKind::StopLimit => "Stop-Limit",
        OrderKind::TakeMarket => "TP-Market",
        OrderKind::TakeLimit => "TP-Limit",
        OrderKind::Scale => "Scale",
        OrderKind::Twap => "TWAP",
    }
}

async fn parse_statuses_send(env: &Env<'_>, m: &Market, action: Value, label: &str) -> Result<OrderResult> {
    let at = mid_now(env, m);
    let sent_at = crate::market::universe::now_ms();
    let r = parse_statuses(&send_l1(env.hl, env.acc, action.clone()).await?);
    record(env, m, &action, &r, label, at, sent_at);
    Ok(r)
}

pub async fn reverse_position(env: &Env<'_>, market_id: &str) -> Result<OrderResult> {
    let m = env.uni.market(market_id).ok_or_else(|| AppError::UnknownMarket(market_id.into()))?;
    let snap = env.snapshot();
    let pos = position_of(&snap, market_id)?;
    let is_buy = !pos.is_long;
    let sz = round_sz(&m, pos.size * Decimal::TWO);
    let mark = env.uni.ctx(&m.id).and_then(|c| c.mark_px.or(c.mid_px));
    let reference = env.book.and_then(|b| b.mid()).or(mark).ok_or_else(|| AppError::Invalid(tr!("Kein Preis verfügbar")))?;
    let px = slippage_px(&m, reference, is_buy, env.settings.slippage_pct);
    let ctx = risk::Context {
        limits: &env.settings.risk,
        market: &m,
        mark,
        position: Some(&pos),
        leverage: Some(pos.leverage),
        closing: false,
        emergency: None,
    };
    risk::check(
        &ctx,
        &[
            Check { is_buy, px, sz: pos.size, reduce_only: true, is_trigger: false, is_market: true },
            Check { is_buy, px, sz: sz - pos.size, reduce_only: false, is_trigger: false, is_market: true },
        ],
    )?;
    guard_open(env, &m, is_buy, px, sz - pos.size, None, false)?;
    let action = json!({ "type": "order", "orders": [wire(m.asset_id, is_buy, px, sz, false, limit_t(Tif::Ioc))], "grouping": "na" });
    parse_statuses_send(env, &m, action, "Umkehren").await
}

pub async fn set_position_tpsl(
    env: &Env<'_>,
    market_id: &str,
    tp: Option<Decimal>,
    sl: Option<Decimal>,
    tps: Option<&[TpLevel]>,
) -> Result<OrderResult> {
    let m = env.uni.market(market_id).ok_or_else(|| AppError::UnknownMarket(market_id.into()))?;
    let snap = env.snapshot();
    let pos = position_of(&snap, market_id)?;
    let is_buy = !pos.is_long;
    let mark = env.uni.ctx(&m.id).and_then(|c| c.mark_px);
    let multi = preview::multi_tps(tps);
    let tp = preview::single_tp(tp, tps);
    if let (Some(levels), Some(mk)) = (&multi, mark) {
        let (legs, errors) = preview::split_tps(&m, levels, pos.size, pos.is_long);
        if let Some(e) = errors.first() {
            return Err(AppError::Invalid(e.clone()));
        }
        if let Some(l) = legs.iter().find(|l| preview::wrong_side(l.px, mk, pos.is_long)) {
            return Err(AppError::Invalid(tr!("TP bei {} liegt auf der falschen Seite des Mark-Preises", l.px)));
        }
    }
    let tp = tp.map(|x| round_px(&m, x, RoundingStrategy::MidpointNearestEven));
    let sl = sl.map(|x| round_px(&m, x, RoundingStrategy::MidpointNearestEven));
    if let Some(mk) = mark {
        if tp.map(|t| if pos.is_long { t <= mk } else { t >= mk }).unwrap_or(false) {
            return Err(AppError::Invalid(tr!("Take-Profit liegt auf der falschen Seite des Mark-Preises")));
        }
        if sl.map(|s| if pos.is_long { s >= mk } else { s <= mk }).unwrap_or(false) {
            return Err(AppError::Invalid(tr!("Stop-Loss liegt auf der falschen Seite des Mark-Preises")));
        }
    }
    if let Some((g, net, user)) = env.guard() {
        if sl.is_none() && g.rules().require_stop {
            return Err(AppError::Risk(tr!("Stop-Loss ist Pflicht: Die Position braucht einen Stop. Zum Entfernen die Position schließen.")));
        }
        let old_sl = snap
            .open_orders
            .iter()
            .find(|o| o.market_id == m.id && o.is_trigger && o.is_buy == is_buy && o.order_type.contains("Stop"))
            .and_then(|o| o.trigger_px);
        if let (Some(old), Some(new)) = (old_sl, sl) {
            g.check_stop_move(net, &user, pos.is_long, old, new)?;
        }
    }
    let old: Vec<u64> = snap
        .open_orders
        .iter()
        .filter(|o| o.market_id == m.id && o.is_trigger && o.reduce_only && o.is_position_tpsl && o.is_buy == is_buy)
        .map(|o| o.oid)
        .collect();
    let old_legs: Vec<u64> = snap
        .open_orders
        .iter()
        .filter(|o| o.market_id == m.id && o.is_trigger && o.reduce_only && !o.is_position_tpsl && o.is_buy == is_buy)
        .filter(|o| o.order_type.contains("Take") && !crate::pro::get().is_some_and(|e| e.owns_oid(o.oid)))
        .map(|o| o.oid)
        .collect();
    let mut orders = Vec::new();
    let mut checks = Vec::new();
    for (trigger, is_tp) in [(tp, true), (sl, false)] {
        let Some(t) = trigger else { continue };
        let px = trigger_worst_px(&m, t, is_buy);
        checks.push(Check { is_buy, px, sz: pos.size, reduce_only: true, is_trigger: true, is_market: true });
        orders.push(wire(m.asset_id, is_buy, px, pos.size, true, trigger_t(true, t, is_tp)));
    }
    if orders.is_empty() && multi.is_none() {
        let all: Vec<u64> = old.iter().chain(&old_legs).copied().collect();
        if !all.is_empty() {
            cancel(env, &all).await?;
        }
        if let Some(e) = crate::pro::get() {
            e.on_stop_set(&m.coin, None);
        }
        return Ok(OrderResult { statuses: vec![], ok: true, message: tr!("TP/SL entfernt"), ..Default::default() });
    }
    let ctx = risk::Context { limits: &env.settings.risk, market: &m, mark, position: Some(&pos), leverage: None, closing: true, emergency: None };
    risk::check(&ctx, &checks)?;
    if !old_legs.is_empty() {
        cancel(env, &old_legs).await?;
    }
    let mut r = if orders.is_empty() {
        OrderResult { statuses: vec![], ok: true, message: String::new(), ..Default::default() }
    } else {
        let action = json!({ "type": "order", "orders": orders, "grouping": "positionTpsl" });
        parse_statuses_send(env, &m, action, "TP/SL").await?
    };
    if let Some(levels) = multi {
        match send_tp_levels(env, &m, pos.is_long, pos.size, &levels).await {
            Ok(t) => {
                r.message = match (r.ok, t.ok, sl.is_some()) {
                    (true, true, true) => tr!("Stop-Loss und {} TPs gesetzt", levels.len()),
                    (true, true, false) => tr!("{} TPs gesetzt", levels.len()),
                    (true, false, _) => t.message.clone(),
                    (false, _, _) => r.message.clone(),
                };
                r.ok &= t.ok;
                r.statuses.extend(t.statuses);
            }
            Err(e) => {
                r.ok = false;
                r.message = if r.message.is_empty() { e.to_string() } else { tr!("{}, aber TPs nicht gesetzt: {}", r.message, e) };
            }
        }
    }
    if r.ok {
        if !old.is_empty() {
            if let Err(e) = cancel(env, &old).await {
                tracing::warn!(%e, "Alte TP/SL nicht storniert");
            }
        }
        if let Some(e) = crate::pro::get() {
            e.on_stop_set(&m.coin, sl);
        }
    }
    Ok(r)
}

pub async fn twap_cancel(env: &Env<'_>, market_id: &str, twap_id: u64) -> Result<OrderResult> {
    let m = env.uni.market(market_id).ok_or_else(|| AppError::UnknownMarket(market_id.into()))?;
    let action = json!({ "type": "twapCancel", "a": m.asset_id, "t": twap_id });
    let r = parse_statuses(&send_l1(env.hl, env.acc, action).await?);
    Ok(OrderResult { message: if r.ok { tr!("TWAP gestoppt") } else { r.message.clone() }, ..r })
}

pub async fn schedule_cancel(hl: &Hyperliquid, acc: &AccountManager, time: Option<u64>) -> Result<()> {
    let action = match time {
        Some(t) => json!({ "type": "scheduleCancel", "time": t }),
        None => json!({ "type": "scheduleCancel" }),
    };
    send_l1(hl, acc, action).await?;
    Ok(())
}

pub async fn kill_switch(env: &Env<'_>) -> Result<OrderResult> {
    let mut msgs = Vec::new();
    let mut ok = true;
    match cancel_all(env, None).await {
        Ok(r) => {
            ok &= r.ok;
            msgs.push(r.message);
        }
        Err(e) => {
            ok = false;
            msgs.push(e.to_string());
        }
    }
    let positions: Vec<String> = env.snapshot().positions.iter().map(|p| p.market_id.clone()).collect();
    for id in positions {
        match close_position(env, &id, Decimal::ONE_HUNDRED, None).await {
            Ok(r) => {
                ok &= r.ok;
                msgs.push(format!("{id}: {}", r.message));
            }
            Err(e) => {
                ok = false;
                msgs.push(format!("{id}: {e}"));
            }
        }
    }
    Ok(OrderResult { statuses: vec![], ok, message: msgs.join(" · "), ..Default::default() })
}
