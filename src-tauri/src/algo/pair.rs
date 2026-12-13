use super::run::{bbo, outcome};
use super::{slice_draft, store, AlgoEngine};
use crate::error::{AppError, Result};
use crate::market::rounding::{round_px, round_sz};
use crate::market::universe::now_ms;
use crate::state::AppState;
use crate::trading::exec::{self, Env};
use crate::trading::preview::slippage_px;
use crate::types::{
    AlgoParams, Candle, CarryMarket, CarryQuote, Market, MarketKind, OrderDraft, OrderKind, Pair, PairDraft, PairKind, PairLeg, PairQuote,
    PairRatio, PairStatus, PairView, Side, Tif,
};
use rust_decimal::prelude::*;
use rust_decimal::MathematicalOps;
use rust_decimal_macros::dec;
use serde_json::json;
use std::collections::HashMap;
use std::time::Duration;

const HOUR_MS: i64 = 3_600_000;
const STATS_DAYS: i64 = 30;
const STATS_TTL_MS: i64 = 30 * 60_000;
const LEVERAGE_TTL_MS: i64 = 60_000;
const FILL_TOLERANCE: Decimal = dec!(0.01);
const CARRY_MAX_GAP_PCT: Decimal = dec!(5);

#[derive(Debug, Clone, Copy, Default)]
pub struct Stats {
    pub beta: Option<Decimal>,
    pub corr: Option<Decimal>,
    pub n: u32,
}

pub(crate) fn excess_leg(ma: &Market, mb: &Market, fa: Decimal, fb: Decimal, sa: Decimal, sb: Decimal) -> Option<(bool, Decimal)> {
    if sa.is_zero() || sb.is_zero() {
        return None;
    }
    let (qa, qb) = (fa / sa, fb / sb);
    if (qa - qb).abs() <= FILL_TOLERANCE {
        return None;
    }
    let (on_a, m, filled, keep) = if qa > qb { (true, ma, fa, round_sz(ma, qb * sa)) } else { (false, mb, fb, round_sz(mb, qa * sb)) };
    let excess = round_sz(m, filled - keep);
    (!excess.is_zero()).then_some((on_a, excess))
}

fn returns(c: &[Candle]) -> HashMap<i64, Decimal> {
    c.windows(2).filter(|w| !w[0].c.is_zero()).map(|w| (w[1].t, w[1].c / w[0].c - Decimal::ONE)).collect()
}

pub fn stats(a: &[Candle], b: &[Candle]) -> Stats {
    let ra = returns(a);
    let rb = returns(b);
    let xy: Vec<(Decimal, Decimal)> = ra.iter().filter_map(|(t, x)| rb.get(t).map(|y| (*x, *y))).collect();
    let n = xy.len();
    if n < 30 {
        return Stats { n: n as u32, ..Default::default() };
    }
    let nd = Decimal::from(n as u64);
    let ma = xy.iter().map(|p| p.0).sum::<Decimal>() / nd;
    let mb = xy.iter().map(|p| p.1).sum::<Decimal>() / nd;
    let (mut cov, mut va, mut vb) = (Decimal::ZERO, Decimal::ZERO, Decimal::ZERO);
    for (x, y) in &xy {
        cov += (x - ma) * (y - mb);
        va += (x - ma) * (x - ma);
        vb += (y - mb) * (y - mb);
    }
    let beta = (!vb.is_zero()).then(|| (cov / vb).round_dp(3));
    let corr = (va * vb).sqrt().filter(|d| !d.is_zero()).map(|d| (cov / d).round_dp(3));
    Stats { beta, corr, n: n as u32 }
}

pub fn ratio_candles(a: &[Candle], b: &[Candle]) -> Vec<Candle> {
    let by: HashMap<i64, &Candle> = b.iter().map(|c| (c.t, c)).collect();
    a.iter()
        .filter_map(|x| {
            let y = by.get(&x.t)?;
            if y.o.is_zero() || y.c.is_zero() || y.h.is_zero() || y.l.is_zero() {
                return None;
            }
            let o = x.o / y.o;
            let c = x.c / y.c;
            let h = (x.h / y.h).max(o).max(c);
            let l = (x.l / y.l).min(o).min(c);
            Some(Candle { t: x.t, o: o.round_dp(8), h: h.round_dp(8), l: l.round_dp(8), c: c.round_dp(8), v: Decimal::ZERO, n: 0 })
        })
        .collect()
}

fn stop_px(m: &Market, is_long: bool, px: Decimal, pct: Decimal) -> Decimal {
    let f = pct / Decimal::ONE_HUNDRED;
    round_px(m, if is_long { px * (Decimal::ONE - f) } else { px * (Decimal::ONE + f) }, RoundingStrategy::MidpointNearestEven)
}

fn price(st: &AppState, m: &Market) -> Option<Decimal> {
    let c = st.core().universe.ctx(&m.id)?;
    match m.kind {
        MarketKind::Spot => c.mid_px.or(c.mark_px),
        _ => c.mark_px.or(c.mid_px),
    }
}

fn leg_draft(m: &Market, is_buy: bool, sz: Decimal, px: Decimal, reduce_only: bool) -> OrderDraft {
    let p = AlgoParams { market_id: m.id.clone(), side: if is_buy { Side::Buy } else { Side::Sell }, reduce_only, ..Default::default() };
    slice_draft(&p, Tif::Ioc, px, sz)
}

pub fn carry_spot(st: &AppState, perp: &Market) -> Option<Market> {
    let core = st.core();
    let spot = {
        let uni = core.universe.state.read();
        spot_for(perp, uni.stored.values().map(|s| &s.market))?
    };
    same_asset(price(st, perp), price(st, &spot)).then_some(spot)
}

pub(crate) fn same_asset(perp_px: Option<Decimal>, spot_px: Option<Decimal>) -> bool {
    match (perp_px, spot_px) {
        (Some(p), Some(s)) if p > Decimal::ZERO && s > Decimal::ZERO => ((s - p) / p * Decimal::ONE_HUNDRED).abs() <= CARRY_MAX_GAP_PCT,
        _ => false,
    }
}

pub(crate) fn spot_for<'a>(perp: &Market, markets: impl Iterator<Item = &'a Market>) -> Option<Market> {
    if perp.kind != MarketKind::Perp || !perp.dex.is_empty() {
        return None;
    }
    markets
        .filter(|m| m.kind == MarketKind::Spot && !m.delisted && m.quote == "USDC" && m.base == perp.coin)
        .min_by_key(|m| (!m.is_canonical, m.asset_id))
        .cloned()
}

impl AlgoEngine {
    async fn pair_stats(&self, st: &AppState, a: &Market, b: &Market) -> Stats {
        let key = (a.coin.clone(), b.coin.clone());
        let now = now_ms();
        if let Some((at, s)) = self.stats.lock().get(&key) {
            if now - at < STATS_TTL_MS {
                return *s;
            }
        }
        let core = st.core();
        let start = now - STATS_DAYS * 24 * HOUR_MS;
        let (ca, cb) = tokio::join!(core.ex.candles(&a.coin, "1h", start, now), core.ex.candles(&b.coin, "1h", start, now));
        let s = match (ca, cb) {
            (Ok(x), Ok(y)) => stats(&x, &y),
            _ => Stats::default(),
        };
        if s.n > 0 {
            self.stats.lock().insert(key, (now, s));
        }
        s
    }

    pub async fn pair_quote(&self, st: &AppState, a: &str, b: &str, notional: Decimal, ratio: PairRatio) -> Result<PairQuote> {
        let core = st.core();
        let ma = core.universe.market(a).ok_or_else(|| AppError::UnknownMarket(a.into()))?;
        let mb = core.universe.market(b).ok_or_else(|| AppError::UnknownMarket(b.into()))?;
        let s = self.pair_stats(st, &ma, &mb).await;
        let (pa, pb) = (price(st, &ma), price(st, &mb));
        let mult = match ratio {
            PairRatio::Notional => Some(Decimal::ONE),
            PairRatio::Beta => s.beta.map(|x| x.abs()).filter(|x| !x.is_zero()),
        };
        let b_notional = mult.map(|x| (notional * x).round_dp(2));
        Ok(PairQuote {
            a_px: pa,
            b_px: pb,
            beta: s.beta,
            corr: s.corr,
            a_size: pa.filter(|p| !p.is_zero()).map(|p| round_sz(&ma, notional / p)),
            b_size: match (pb, b_notional) {
                (Some(p), Some(n)) if !p.is_zero() => Some(round_sz(&mb, n / p)),
                _ => None,
            },
            b_notional,
            samples: s.n,
        })
    }

    pub async fn pair_ratio(&self, st: &AppState, a: &str, b: &str, interval: &str, start: i64) -> Result<Vec<Candle>> {
        let core = st.core();
        let ma = core.universe.market(a).ok_or_else(|| AppError::UnknownMarket(a.into()))?;
        let mb = core.universe.market(b).ok_or_else(|| AppError::UnknownMarket(b.into()))?;
        let now = now_ms();
        let (ca, cb) = tokio::join!(core.ex.candles(&ma.coin, interval, start, now), core.ex.candles(&mb.coin, interval, start, now));
        Ok(ratio_candles(&ca?, &cb?))
    }

    pub fn carry_markets(&self, st: &AppState) -> Vec<CarryMarket> {
        let core = st.core();
        let perps: Vec<Market> = core
            .universe
            .state
            .read()
            .stored
            .values()
            .map(|s| s.market.clone())
            .filter(|m| m.kind == MarketKind::Perp && m.dex.is_empty() && !m.delisted)
            .collect();
        let mut out: Vec<CarryMarket> = perps
            .iter()
            .filter_map(|p| carry_spot(st, p).map(|s| CarryMarket { perp_id: p.id.clone(), spot_id: s.id, coin: p.coin.clone() }))
            .collect();
        out.sort_by(|a, b| a.coin.cmp(&b.coin));
        out
    }

    async fn leverage_of(&self, st: &AppState, m: &Market) -> u32 {
        let now = now_ms();
        if let Some((at, l)) = self.leverage.lock().get(&m.coin) {
            if now - at < LEVERAGE_TTL_MS {
                return *l;
            }
        }
        if let Some(l) = st.accounts.snapshot.read().positions.iter().find(|p| p.coin == m.coin).map(|p| p.leverage) {
            return l;
        }
        let Some(user) = st.accounts.active().map(|a| a.user) else { return 1 };
        let core = st.core();
        let v = core.hl.info.post(json!({ "type": "activeAssetData", "user": user, "coin": m.coin }), 0).await.ok();
        let l = v.and_then(|v| v.get("leverage")?.get("value")?.as_u64()).map(|x| x as u32).filter(|x| *x > 0).unwrap_or(1);
        self.leverage.lock().insert(m.coin.clone(), (now, l));
        l
    }

    pub async fn carry_quote(&self, st: &AppState, perp_id: &str, notional: Decimal) -> Result<CarryQuote> {
        let core = st.core();
        let perp = core.universe.market(perp_id).ok_or_else(|| AppError::UnknownMarket(perp_id.into()))?;
        let spot = carry_spot(st, &perp).ok_or_else(|| AppError::Invalid("Kein Spot-Paar gegen USDC mit gleichem Preis".into()))?;
        let pc = core.universe.ctx(&perp.id);
        let perp_mark = pc.as_ref().and_then(|c| c.mark_px);
        let spot_mid = price(st, &spot);
        let year = Decimal::from(24 * 365) * Decimal::ONE_HUNDRED;
        let predicted = match crate::screener::get() {
            Some(s) => s.predicted(&perp.coin).await,
            None => None,
        };
        let leverage = self.leverage_of(st, &perp).await;
        let liq_gap = Decimal::ONE_HUNDRED / Decimal::from(leverage) - Decimal::from(50) / Decimal::from(perp.max_leverage.unwrap_or(leverage).max(1));
        Ok(CarryQuote {
            perp_mark,
            spot_mid,
            basis_pct: match (perp_mark, spot_mid) {
                (Some(p), Some(s)) if !s.is_zero() => Some(((p - s) / s * Decimal::ONE_HUNDRED).round_dp(3)),
                _ => None,
            },
            funding_apr: pc.and_then(|c| c.funding).map(|f| (f * year).round_dp(2)),
            predicted_apr: predicted.map(|f| (f * year).round_dp(2)),
            leverage,
            stop_suggest_pct: (liq_gap > Decimal::ZERO).then(|| (liq_gap / Decimal::TWO).round_dp(2)),
            size: spot_mid.filter(|s| !s.is_zero()).map(|s| round_sz(&perp, round_sz(&spot, notional / s))),
        })
    }

    async fn ioc_leg(&self, st: &AppState, m: &Market, is_buy: bool, sz: Decimal, stop: Option<Decimal>, reduce_only: bool) -> Result<(Decimal, Option<Decimal>)> {
        let core = st.core();
        let settings = st.settings();
        let (bid, ask) = bbo(st, &core, m).await.ok_or_else(|| AppError::Invalid(format!("{}: kein Orderbuch", m.display)))?;
        let px = slippage_px(m, if is_buy { ask } else { bid }, is_buy, settings.slippage_pct);
        let book = crate::pro::protect::book(st, &m.id);
        let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: book.as_ref() };
        let r = exec::place_slice(&env, &leg_draft(m, is_buy, sz, px, reduce_only), stop).await?;
        let (fsz, avg, err, _) = outcome(&r);
        if fsz.is_zero() {
            if let Some(e) = err {
                return Err(AppError::Exchange(e));
            }
        }
        Ok((fsz, avg))
    }

    async fn wait_leg(&self, st: &AppState, m: &Market, is_long: bool, min: Decimal) -> bool {
        for _ in 0..25 {
            let ok = {
                let snap = st.accounts.snapshot.read();
                match m.kind {
                    MarketKind::Spot => snap.balances.iter().any(|b| b.coin == m.base && b.available >= min),
                    _ => snap.positions.iter().any(|p| p.market_id == m.id && p.is_long == is_long && p.size >= min),
                }
            };
            if ok {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        false
    }

    async fn reduce_leg(&self, st: &AppState, m: &Market, is_long: bool, sz: Decimal) -> Result<Decimal> {
        self.wait_leg(st, m, is_long, sz * (Decimal::ONE - FILL_TOLERANCE)).await;
        match m.kind {
            MarketKind::Spot => {
                let have = st.accounts.snapshot.read().balances.iter().find(|b| b.coin == m.base).map(|b| b.available).unwrap_or_default();
                let sz = round_sz(m, sz.min(have));
                if sz.is_zero() {
                    return Err(AppError::Invalid(format!("Kein verfügbarer {}-Bestand", m.base)));
                }
                self.ioc_leg(st, m, false, sz, None, false).await.map(|r| r.0)
            }
            _ => self.ioc_leg(st, m, !is_long, sz, None, true).await.map(|r| r.0),
        }
    }

    pub async fn open_pair(&self, st: &AppState, d: PairDraft) -> Result<Pair> {
        let (net, account) = self.ensure_scope().ok_or_else(|| AppError::Invalid("Kein aktives Konto".into()))?;
        let core = st.core();
        let settings = st.settings();
        let ma = core.universe.market(&d.a).ok_or_else(|| AppError::UnknownMarket(d.a.clone()))?;
        let mb = core.universe.market(&d.b).ok_or_else(|| AppError::UnknownMarket(d.b.clone()))?;
        if ma.id == mb.id {
            return Err(AppError::Invalid("Zwei verschiedene Märkte wählen".into()));
        }
        if d.notional <= Decimal::ZERO {
            return Err(AppError::Invalid("Größe fehlt".into()));
        }
        for pct in [d.stop_pct_a, d.stop_pct_b].into_iter().flatten() {
            if pct <= Decimal::ZERO || pct >= Decimal::from(50) {
                return Err(AppError::Invalid("Stop je Leg zwischen 0 und 50 %".into()));
            }
        }
        let (long_a, sa, sb, stop_a, stop_b, beta) = match d.kind {
            PairKind::Pair => {
                if ma.kind != MarketKind::Perp || mb.kind != MarketKind::Perp {
                    return Err(AppError::Invalid("Pair-Ticket nur mit Perps".into()));
                }
                let q = self.pair_quote(st, &ma.id, &mb.id, d.notional, d.ratio).await?;
                let sa = q.a_size.filter(|x| !x.is_zero()).ok_or_else(|| AppError::Invalid(format!("{}: Größe zu klein oder kein Preis", ma.display)))?;
                let sb = q.b_size.filter(|x| !x.is_zero()).ok_or_else(|| {
                    AppError::Invalid(if d.ratio == PairRatio::Beta { "Beta nicht verfügbar".into() } else { format!("{}: Größe zu klein oder kein Preis", mb.display) })
                })?;
                (d.long_a, sa, sb, d.stop_pct_a, d.stop_pct_b, q.beta)
            }
            PairKind::Carry => {
                if ma.kind != MarketKind::Spot || carry_spot(st, &mb).map(|s| s.id) != Some(ma.id.clone()) {
                    return Err(AppError::Invalid("Carry nur mit gleichnamigem Spot-Paar gleichen Preises".into()));
                }
                let q = self.carry_quote(st, &mb.id, d.notional).await?;
                let sz = q.size.filter(|x| !x.is_zero()).ok_or_else(|| AppError::Invalid("Größe zu klein".into()))?;
                (true, sz, sz, None, d.stop_pct_b, None)
            }
        };
        let mode = d.stop_mode.unwrap_or(settings.pro.stop_mode);
        let legs = [(&ma, long_a, sa, stop_a), (&mb, !long_a, sb, stop_b)];
        let mut stops = [None, None];
        for (i, (m, is_long, sz, pct)) in legs.iter().enumerate() {
            let px = price(st, m).ok_or_else(|| AppError::Invalid(format!("{}: kein Preis", m.display)))?;
            let sl = pct.filter(|_| m.kind == MarketKind::Perp).map(|p| stop_px(m, *is_long, px, p));
            stops[i] = sl;
            let book = crate::pro::protect::book(st, &m.id);
            let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: book.as_ref() };
            let draft = OrderDraft { kind: OrderKind::Market, px: None, sl, stop_mode: sl.map(|_| mode), ..leg_draft(m, *is_long, *sz, px, false) };
            exec::precheck(&env, &draft).map_err(|e| AppError::Invalid(format!("{}: {e}", m.display)))?;
        }
        let ra = self.ioc_leg(st, &ma, long_a, sa, stops[0], false).await;
        let rb = self.ioc_leg(st, &mb, !long_a, sb, stops[1], false).await;
        let mut notes: Vec<String> = Vec::new();
        let (mut fa, pa) = ra.unwrap_or_else(|e| {
            notes.push(format!("{}: {e}", ma.display));
            (Decimal::ZERO, None)
        });
        let (mut fb, pb) = rb.unwrap_or_else(|e| {
            notes.push(format!("{}: {e}", mb.display));
            (Decimal::ZERO, None)
        });
        if fa.is_zero() && fb.is_zero() {
            return Err(AppError::Invalid(if notes.is_empty() { "Keines der beiden Legs wurde gefüllt".into() } else { notes.join("; ") }));
        }
        let mut status = PairStatus::Open;
        if fa.is_zero() || fb.is_zero() {
            let (m, is_long, sz, other) = if fa.is_zero() { (&mb, !long_a, fb, &ma) } else { (&ma, long_a, fa, &mb) };
            let text = match self.reduce_leg(st, m, is_long, sz).await {
                Ok(x) if x >= sz * (Decimal::ONE - FILL_TOLERANCE) => format!("{} nicht gefüllt, {} wieder geschlossen", other.display, m.display),
                Ok(x) => format!("{} nicht gefüllt, von {} nur {x} von {sz} geschlossen", other.display, m.display),
                Err(e) => format!("{} nicht gefüllt, {} ließ sich nicht schließen: {e}", other.display, m.display),
            };
            notes.push(text.clone());
            self.alarm("Paar nicht eröffnet", &text);
            status = PairStatus::Failed;
        } else {
            if let Some((on_a, excess)) = excess_leg(&ma, &mb, fa, fb, sa, sb) {
                let (m, is_long) = if on_a { (&ma, long_a) } else { (&mb, !long_a) };
                {
                    match self.reduce_leg(st, m, is_long, excess).await {
                        Ok(x) => {
                            if on_a {
                                fa -= x;
                            } else {
                                fb -= x;
                            }
                            let text = format!("Ausgleich: {} um {x} reduziert", m.display);
                            notes.push(text.clone());
                            self.notify(crate::types::NoticeLevel::Warning, "Paar ausgeglichen", &text);
                        }
                        Err(e) => {
                            let text = format!("Ausgleich von {} fehlgeschlagen: {e}", m.display);
                            notes.push(text.clone());
                            self.alarm("Paar unausgeglichen", &text);
                        }
                    }
                }
            }
        }
        let now = now_ms();
        let leg = |m: &Market, is_long: bool, size: Decimal, target: Decimal, entry: Option<Decimal>, pct: Option<Decimal>| PairLeg {
            market_id: m.id.clone(),
            coin: m.coin.clone(),
            display: m.display.clone(),
            is_long,
            size: if status == PairStatus::Failed { Decimal::ZERO } else { size },
            target,
            entry,
            stop_pct: pct.filter(|_| m.kind == MarketKind::Perp),
            plan_id: None,
            perp: m.kind == MarketKind::Perp,
        };
        let mut pair = Pair {
            net,
            account,
            kind: d.kind,
            ratio: d.ratio,
            beta,
            a: leg(&ma, long_a, fa, sa, pa, stop_a),
            b: leg(&mb, !long_a, fb, sb, pb, stop_b),
            stop_mode: Some(mode),
            status,
            note: (!notes.is_empty()).then(|| notes.join("; ")),
            created: now,
            updated: now,
            ..Default::default()
        };
        store::insert_pair(&self.db, &mut pair)?;
        self.pairs.write().push(pair.clone());
        if status == PairStatus::Open {
            self.protect_pair(st, pair.id).await;
        }
        self.emit_now(st);
        Ok(self.pairs.read().iter().find(|p| p.id == pair.id).cloned().unwrap_or(pair))
    }

    async fn protect_pair(&self, st: &AppState, id: i64) {
        let Some(pro) = crate::pro::get() else { return };
        let Some(p) = self.pairs.read().iter().find(|p| p.id == id).cloned() else { return };
        let core = st.core();
        let settings = st.settings();
        let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: None };
        let mode = p.stop_mode.unwrap_or(settings.pro.stop_mode);
        let label = if p.kind == PairKind::Carry { "Carry" } else { "Pair" };
        let mut plans = [None, None];
        for (i, l) in [&p.a, &p.b].into_iter().enumerate() {
            let (Some(pct), Some(entry), true) = (l.stop_pct, l.entry, l.perp) else { continue };
            let Some(m) = core.universe.market(&l.market_id) else { continue };
            if !self.wait_leg(st, &m, l.is_long, l.size * (Decimal::ONE - FILL_TOLERANCE)).await {
                self.alarm("Paar ohne Stop", &format!("{}: Position noch nicht sichtbar, Schutzwächter übernimmt", l.display));
                continue;
            }
            let stop = stop_px(&m, l.is_long, entry, pct);
            if let Some((plan, created)) = pro.adopt(&env, &m.id, l.is_long, stop, mode, label).await {
                if !created {
                    let _ = pro.reprotect(&env, plan).await;
                }
                plans[i] = Some(plan);
            }
        }
        self.update_pair(id, |x| {
            x.a.plan_id = plans[0].or(x.a.plan_id);
            x.b.plan_id = plans[1].or(x.b.plan_id);
        });
    }

    pub(crate) fn update_pair<R>(&self, id: i64, f: impl FnOnce(&mut Pair) -> R) -> Option<R> {
        let mut list = self.pairs.write();
        let p = list.iter_mut().find(|p| p.id == id)?;
        let r = f(p);
        p.updated = now_ms();
        if let Err(e) = store::save_pair(&self.db, p) {
            tracing::warn!(%e, "Paar nicht gespeichert");
        }
        Some(r)
    }

    pub async fn close_pair(&self, st: &AppState, id: i64) -> Result<()> {
        if !self.pair_busy.lock().insert(id) {
            return Ok(());
        }
        let r = self.close_inner(st, id).await;
        self.pair_busy.lock().remove(&id);
        self.emit_now(st);
        r
    }

    async fn close_inner(&self, st: &AppState, id: i64) -> Result<()> {
        let p = self.pairs.read().iter().find(|p| p.id == id).cloned().ok_or_else(|| AppError::Invalid("Paar fehlt".into()))?;
        if p.status != PairStatus::Open {
            return Ok(());
        }
        self.update_pair(id, |x| x.status = PairStatus::Closing);
        let core = st.core();
        let mut errs = Vec::new();
        for l in [&p.a, &p.b] {
            let Some(m) = core.universe.market(&l.market_id) else { continue };
            let have = {
                let snap = st.accounts.snapshot.read();
                if l.perp {
                    snap.positions.iter().find(|x| x.market_id == l.market_id && x.is_long == l.is_long).map(|x| x.size).unwrap_or_default()
                } else {
                    snap.balances.iter().find(|b| b.coin == m.base).map(|b| b.available).unwrap_or_default()
                }
            };
            let sz = round_sz(&m, l.size.min(have));
            if sz.is_zero() {
                continue;
            }
            if let Err(e) = self.reduce_leg(st, &m, l.is_long, sz).await {
                errs.push(format!("{}: {e}", l.display));
            }
        }
        let ok = errs.is_empty();
        self.update_pair(id, |x| {
            x.status = if ok { PairStatus::Closed } else { PairStatus::Open };
            x.note = Some(if ok { "Geschlossen".into() } else { errs.join("; ") });
        });
        if !ok {
            self.alarm("Paar nicht vollständig geschlossen", &errs.join("; "));
        }
        Ok(())
    }

    pub(crate) fn watch_pairs(&self, st: &AppState) {
        let open: Vec<Pair> = self.pairs.read().iter().filter(|p| p.status == PairStatus::Open).cloned().collect();
        if open.is_empty() {
            return;
        }
        let snap = st.accounts.snapshot.read().clone();
        if snap.loading {
            return;
        }
        let core = st.core();
        for p in open {
            let legs: Vec<&PairLeg> = [&p.a, &p.b].into_iter().filter(|l| l.perp).collect();
            let gone = !legs.is_empty() && legs.iter().all(|l| !snap.positions.iter().any(|x| x.market_id == l.market_id && x.is_long == l.is_long));
            if !gone {
                continue;
            }
            let spot_left = [&p.a, &p.b].into_iter().filter(|l| !l.perp).find(|l| {
                let base = core.universe.market(&l.market_id).map(|m| m.base);
                snap.balances.iter().any(|b| Some(&b.coin) == base.as_ref() && b.available >= l.size * dec!(0.5))
            });
            match spot_left {
                Some(l) => {
                    let note = format!("Perp-Leg geschlossen, {} noch im Bestand", l.display);
                    if p.note.as_deref() != Some(note.as_str()) {
                        self.update_pair(p.id, |x| x.note = Some(note.clone()));
                        self.alarm("Carry einseitig", &format!("{}: {note}. Über „Schließen“ verkaufen.", p.a.display));
                    }
                }
                None => {
                    self.update_pair(p.id, |x| {
                        x.status = PairStatus::Closed;
                        x.note = Some("Positionen geschlossen".into());
                    });
                }
            }
        }
    }

    pub(crate) fn views(&self, st: &AppState) -> Vec<PairView> {
        let core = st.core();
        let snap = st.accounts.snapshot.read();
        self.pairs
            .read()
            .iter()
            .map(|p| {
                let live = matches!(p.status, PairStatus::Open | PairStatus::Closing);
                let leg_pnl = |l: &PairLeg| -> Option<Decimal> {
                    if !live || l.size.is_zero() {
                        return None;
                    }
                    if l.perp {
                        let pos = snap.positions.iter().find(|x| x.market_id == l.market_id && x.is_long == l.is_long)?;
                        if pos.size.is_zero() {
                            return None;
                        }
                        Some((pos.unrealized_pnl * l.size.min(pos.size) / pos.size).round_dp(2))
                    } else {
                        let c = core.universe.ctx(&l.market_id)?;
                        let mid = c.mid_px.or(c.mark_px)?;
                        let dir = if l.is_long { Decimal::ONE } else { -Decimal::ONE };
                        Some(((mid - l.entry?) * l.size * dir).round_dp(2))
                    }
                };
                let (a, b) = (leg_pnl(&p.a), leg_pnl(&p.b));
                PairView {
                    pair: p.clone(),
                    pnl: match (a, b) {
                        (Some(x), Some(y)) => Some(x + y),
                        _ => None,
                    },
                    a_pnl: a,
                    b_pnl: b,
                }
            })
            .collect()
    }
}
