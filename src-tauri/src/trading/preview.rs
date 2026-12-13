use crate::tr;
use crate::market::book::OrderBook;
use crate::market::rounding::{lot, round_px, round_px_nearest, round_sz, tick_at};
use crate::pro::plan;
use crate::types::{
    Market, MarketKind, OrderDraft, OrderKind, OrderPreview, Position, PreviewLeg, ProSettings, RiskLimits, SizeUnit, StopMode, Tif, TpLevel,
    TpLevelPreview,
};
use rust_decimal::prelude::*;
use rust_decimal_macros::dec;

pub const MIN_NOTIONAL: Decimal = dec!(10);

pub struct Inputs<'a> {
    pub market: &'a Market,
    pub mark: Option<Decimal>,
    pub book: Option<&'a OrderBook>,
    pub slippage_pct: Decimal,
    pub available_base: Option<Decimal>,
    pub leverage: Option<u32>,
    pub is_cross: bool,
    pub fees: Option<(Decimal, Decimal)>,
    pub cross_free: Option<Decimal>,
    pub limits: Option<&'a RiskLimits>,
    pub position: Option<&'a Position>,
    /// Standard-Stop-Modus aus den Einstellungen (der Entwurf kann ihn überschreiben).
    pub stop_mode: StopMode,
    pub pro: Option<&'a ProSettings>,
    /// 1 R in USD aus den Regeln (festes Risiko), sonst Risiko bis zum lokalen Stop.
    pub one_r: Option<Decimal>,
}

/// Wirksamer Stop-Modus eines Entwurfs: Stealth nur für öffnende Perp-Orders.
pub fn stop_mode_of(d: &OrderDraft, i: &Inputs) -> StopMode {
    if i.market.kind != MarketKind::Perp || d.reduce_only || d.kind == OrderKind::Twap {
        return StopMode::Exchange;
    }
    d.stop_mode.unwrap_or(i.stop_mode)
}

/// Notfall-Stop zum lokalen Stop eines Stealth-Entwurfs.
pub fn emergency_for(d: &OrderDraft, p: &OrderPreview, i: &Inputs) -> Option<super::risk::Emergency> {
    if stop_mode_of(d, i) != StopMode::Stealth {
        return None;
    }
    let m = i.market;
    let pro = i.pro?;
    let is_long = d.side.is_buy();
    let entry = if d.kind == OrderKind::Scale {
        let sz: Decimal = p.legs.iter().map(|l| l.sz).sum();
        (!sz.is_zero()).then(|| p.legs.iter().map(|l| l.px * l.sz).sum::<Decimal>() / sz)
    } else {
        p.est_px.or(p.px).or(p.trigger_px).or(i.mark)
    }?;
    let stop = p.sl?;
    let size = p.sz?;
    let px = round_px_nearest(m, plan::emergency_px(is_long, entry, stop, pro.emergency_factor)?);
    let one_r = i.one_r.unwrap_or_else(|| plan::loss_at(is_long, entry, stop, size));
    Some(super::risk::Emergency {
        is_long,
        entry,
        local_stop: stop,
        px,
        size,
        liq: p.liq_px,
        liq_gap_pct: pro.emergency_liq_gap_pct,
        max_r: pro.emergency_max_r,
        one_r,
    })
}

pub fn max_leverage_for(m: &Market, notional: Decimal) -> Option<u32> {
    let mut best = m.max_leverage;
    for t in &m.margin_tiers {
        if notional >= t.lower_bound {
            best = Some(t.max_leverage);
        }
    }
    best
}

pub fn slippage_px(m: &Market, reference: Decimal, is_buy: bool, pct: Decimal) -> Decimal {
    let f = pct / Decimal::ONE_HUNDRED;
    let raw = if is_buy { reference * (Decimal::ONE + f) } else { reference * (Decimal::ONE - f) };
    let mode = if is_buy { RoundingStrategy::ToNegativeInfinity } else { RoundingStrategy::ToPositiveInfinity };
    round_px(m, raw, mode)
}

pub fn outcome(entry: Decimal, exit: Decimal, szi: Decimal, margin: Option<Decimal>) -> (Decimal, Option<Decimal>) {
    let pnl = ((exit - entry) * szi).round_dp(2);
    let roe = margin.filter(|m| !m.is_zero()).map(|m| ((exit - entry) * szi / m * Decimal::ONE_HUNDRED).round_dp(2));
    (pnl, roe)
}

pub fn reward_risk(tp_pnl: Option<Decimal>, sl_pnl: Option<Decimal>) -> Option<Decimal> {
    match (tp_pnl, sl_pnl) {
        (Some(t), Some(s)) if t > Decimal::ZERO && s < Decimal::ZERO => Some((t / -s).round_dp(2)),
        _ => None,
    }
}

pub struct TpLeg {
    pub px: Decimal,
    pub pct: Decimal,
    pub sz: Decimal,
}

pub fn multi_tps(tps: Option<&[TpLevel]>) -> Option<Vec<TpLevel>> {
    let v: Vec<TpLevel> = tps?.iter().filter(|l| l.px > Decimal::ZERO && l.pct > Decimal::ZERO).cloned().collect();
    match v.as_slice() {
        [] => None,
        [one] if one.pct >= Decimal::ONE_HUNDRED => None,
        _ => Some(v),
    }
}

pub fn single_tp(tp: Option<Decimal>, tps: Option<&[TpLevel]>) -> Option<Decimal> {
    if multi_tps(tps).is_some() {
        return None;
    }
    tp.or_else(|| tps.and_then(|v| v.iter().find(|l| l.px > Decimal::ZERO && l.pct > Decimal::ZERO)).map(|l| l.px))
}

pub fn split_tps(m: &Market, levels: &[TpLevel], total: Decimal, is_long: bool) -> (Vec<TpLeg>, Vec<String>) {
    let mut errors = Vec::new();
    let sum: Decimal = levels.iter().map(|l| l.pct).sum();
    if sum > Decimal::ONE_HUNDRED {
        errors.push(tr!("Die TP-Anteile ergeben zusammen {} %, möglich sind höchstens 100 %", sum.normalize()));
        return (vec![], errors);
    }
    let mut sorted = levels.to_vec();
    sorted.sort_by(|a, b| if is_long { a.px.cmp(&b.px) } else { b.px.cmp(&a.px) });
    let full = sum == Decimal::ONE_HUNDRED;
    let n = sorted.len();
    let mut used = Decimal::ZERO;
    let mut legs = Vec::new();
    for (k, l) in sorted.iter().enumerate() {
        let raw = if full && k + 1 == n { total - used } else { total * l.pct / Decimal::ONE_HUNDRED };
        let sz = round_sz(m, raw.max(Decimal::ZERO));
        if sz.is_zero() {
            errors.push(tr!("TP bei {}: {} % ergeben weniger als die Mindestgröße {}", round_px_nearest(m, l.px), l.pct.normalize(), lot(m)));
            continue;
        }
        used += sz;
        legs.push(TpLeg { px: round_px_nearest(m, l.px), pct: l.pct, sz });
    }
    (legs, errors)
}

pub fn level_previews(legs: &[TpLeg], entry: Decimal, is_long: bool, margin: Option<Decimal>) -> Vec<TpLevelPreview> {
    legs.iter()
        .map(|l| {
            let (pnl, roe) = outcome(entry, l.px, if is_long { l.sz } else { -l.sz }, margin);
            TpLevelPreview { px: l.px, pct: l.pct, sz: l.sz, pnl: Some(pnl), roe }
        })
        .collect()
}

pub fn levels_total(levels: &[TpLevelPreview]) -> (Option<Decimal>, Option<Decimal>) {
    if levels.is_empty() {
        return (None, None);
    }
    let pnl: Decimal = levels.iter().filter_map(|l| l.pnl).sum();
    let roe: Option<Decimal> = levels.iter().map(|l| l.roe).sum();
    (Some(pnl), roe)
}

pub fn wrong_side(px: Decimal, reference: Decimal, is_long: bool) -> bool {
    if is_long {
        px <= reference
    } else {
        px >= reference
    }
}

pub fn build(d: &OrderDraft, i: &Inputs) -> OrderPreview {
    let m = i.market;
    let mut p = OrderPreview { lot: lot(m), ..Default::default() };
    let is_buy = d.side.is_buy();

    let limit_px = if d.kind.has_limit_px() { d.px.map(|x| round_px_nearest(m, x)) } else { None };
    let trigger_px = if d.kind.is_trigger() { d.trigger_px.map(|x| round_px_nearest(m, x)) } else { None };
    p.px = limit_px;
    p.trigger_px = trigger_px;

    let reference = match d.kind {
        OrderKind::Limit | OrderKind::StopLimit | OrderKind::TakeLimit => limit_px,
        OrderKind::StopMarket | OrderKind::TakeMarket => trigger_px,
        OrderKind::Scale => d.scale.as_ref().map(|s| (s.start_px + s.end_px) / Decimal::TWO),
        OrderKind::Market | OrderKind::Twap => i.mark.or_else(|| i.book.and_then(|b| b.mid())),
    };
    p.tick = tick_at(m, reference.or(i.mark).unwrap_or(Decimal::ONE));

    let mut sz = match (d.size_pct, d.size, d.size_unit) {
        (Some(pct), _, _) => match i.available_base {
            Some(av) => Some(av * pct / Decimal::ONE_HUNDRED),
            None => {
                p.warnings.push(tr!("Prozent-Größe braucht ein aktives Konto"));
                None
            }
        },
        (None, Some(s), SizeUnit::Base) => Some(s),
        (None, Some(s), SizeUnit::Quote) => match reference {
            Some(r) if !r.is_zero() => Some(s / r),
            _ => None,
        },
        _ => None,
    };
    sz = sz.map(|s| round_sz(m, s));
    p.sz = sz;

    if matches!(d.kind, OrderKind::Market) {
        if let (Some(b), Some(s)) = (i.book, sz) {
            if let Some((avg, _worst)) = b.sweep(is_buy, s) {
                p.est_px = Some(round_px_nearest(m, avg));
                if let Some(mid) = b.mid() {
                    if !mid.is_zero() {
                        p.slippage_pct = Some(((avg - mid).abs() / mid * Decimal::ONE_HUNDRED).round_dp(3));
                    }
                }
            } else {
                p.warnings.push(tr!("Orderbuch zu dünn für eine Schätzung"));
            }
        }
        if let Some(r) = reference {
            p.px = Some(slippage_px(m, r, is_buy, i.slippage_pct));
        }
    }

    if d.kind == OrderKind::Twap {
        p.est_px = reference;
    }
    let fill_ref = p.est_px.or(reference);
    p.notional = match (sz, fill_ref) {
        (Some(s), Some(r)) => Some((s * r).round_dp(2)),
        _ => None,
    };

    if let (Some(n), Some(s)) = (p.notional, sz) {
        let taker_like = matches!(d.kind, OrderKind::Market | OrderKind::StopMarket | OrderKind::TakeMarket | OrderKind::Twap)
            || (d.kind == OrderKind::Limit && d.tif == Tif::Ioc);
        if let Some((taker, maker)) = i.fees {
            let rate = if taker_like || d.tif != Tif::Alo { taker } else { maker };
            p.fee = Some((n * rate).round_dp(4));
        }
        if m.kind == MarketKind::Perp && !d.reduce_only && !s.is_zero() {
            let lev = Decimal::from(i.leverage.unwrap_or(1).max(1));
            let margin = n / lev;
            p.margin = Some(margin.round_dp(2));
            if let (Some(entry), Some(maxl)) = (fill_ref, max_leverage_for(m, n)) {
                let l = Decimal::ONE / Decimal::from(2 * maxl.max(1));
                let side = if is_buy { Decimal::ONE } else { -Decimal::ONE };
                let avail = if i.is_cross { i.cross_free.map(|f| f + margin) } else { Some(margin) }.map(|a| a - n * l);
                if let Some(avail) = avail {
                    let denom = Decimal::ONE - l * side;
                    if !denom.is_zero() {
                        let liq = entry - side * avail / s / denom;
                        if liq > Decimal::ZERO {
                            p.liq_px = Some(round_px_nearest(m, liq));
                        }
                    }
                }
            }
            if let (Some(lev), Some(maxl)) = (i.leverage, max_leverage_for(m, n)) {
                if lev > maxl {
                    p.errors.push(tr!("Bei dieser Größe sind höchstens {}x erlaubt", maxl));
                }
            }
        }
    }

    let multi = multi_tps(d.tps.as_deref());
    p.tp = single_tp(d.tp, d.tps.as_deref()).map(|x| round_px_nearest(m, x));
    p.sl = d.sl.map(|x| round_px_nearest(m, x));

    p.stop_mode = stop_mode_of(d, i);
    if p.stop_mode == StopMode::Stealth && p.sl.is_none() {
        p.warnings.push("Stealth braucht einen lokalen Stop".into());
    }
    if multi.is_some() {
        if p.stop_mode == StopMode::Stealth {
            p.errors.push(tr!("Mehrere TPs liegen an der Börse und passen nicht zum Stealth-Modus. Nutze dafür Bracket-Ziele."));
        }
        if d.targets.as_ref().is_some_and(|t| !t.is_empty()) {
            p.errors.push(tr!("Mehrere TPs und Bracket-Ziele lassen sich nicht kombinieren"));
        }
    }

    if let (OrderKind::Scale, Some(sc), Some(total)) = (d.kind, d.scale.as_ref(), sz) {
        let n = sc.count.clamp(2, 50);
        let skew = if sc.skew <= Decimal::ZERO { Decimal::ONE } else { sc.skew };
        let steps = Decimal::from(n - 1);
        let weights: Vec<Decimal> = (0..n).map(|k| Decimal::ONE + (skew - Decimal::ONE) * Decimal::from(k) / steps).collect();
        let sum: Decimal = weights.iter().copied().sum();
        for (k, w) in weights.iter().enumerate() {
            let px = round_px_nearest(m, sc.start_px + (sc.end_px - sc.start_px) * Decimal::from(k as u32) / steps);
            let leg_sz = round_sz(m, total * *w / sum);
            if leg_sz.is_zero() {
                p.errors.push(tr!("Scale: Größe pro Order unter der Mindestgröße"));
                break;
            }
            if leg_sz * px < MIN_NOTIONAL {
                p.errors.push(tr!("Scale: Order zu {} unter dem Mindestwert von {}", px, MIN_NOTIONAL));
                break;
            }
            p.legs.push(PreviewLeg { px, sz: leg_sz });
        }
    }

    if m.delisted {
        p.errors.push(tr!("Markt ist delistet"));
    }
    if m.kind == MarketKind::Outcome {
        p.errors.push(tr!("Outcome-Märkte sind nur zur Anzeige freigeschaltet"));
    }
    if d.kind.has_limit_px() && p.px.is_none() {
        p.errors.push(tr!("Preis fehlt"));
    }
    if d.kind.is_trigger() && p.trigger_px.is_none() {
        p.errors.push(tr!("Trigger-Preis fehlt"));
    }
    match sz {
        None => p.errors.push(tr!("Größe fehlt")),
        Some(s) if s.is_zero() => p.errors.push(tr!("Größe unter der Mindestgröße {}", lot(m))),
        _ => {}
    }
    if let Some(n) = p.notional {
        if n < MIN_NOTIONAL && !d.reduce_only && d.kind != OrderKind::Scale {
            let unit = if m.kind == MarketKind::Spot { m.quote.as_str() } else { "USD" };
            p.errors.push(tr!("Mindestwert {} {}", MIN_NOTIONAL, unit));
        }
    }
    if m.kind == MarketKind::Spot && (p.tp.is_some() || p.sl.is_some() || multi.is_some()) {
        p.warnings.push(tr!("TP/SL nur für Perps"));
    }
    if let (Some(tp), Some(r)) = (p.tp, fill_ref) {
        if (is_buy && tp <= r) || (!is_buy && tp >= r) {
            p.errors.push(tr!("Take-Profit liegt auf der falschen Seite des Preises"));
        }
    }
    if let (Some(sl), Some(r)) = (p.sl, fill_ref) {
        if (is_buy && sl >= r) || (!is_buy && sl <= r) {
            p.errors.push(tr!("Stop-Loss liegt auf der falschen Seite des Preises"));
        }
    }
    if let (Some(s), Some(entry)) = (sz, fill_ref) {
        let szi = if is_buy { s } else { -s };
        if let Some(tp) = p.tp {
            let (pnl, roe) = outcome(entry, tp, szi, p.margin);
            if pnl > Decimal::ZERO {
                p.tp_pnl = Some(pnl);
                p.tp_roe = roe;
            }
        }
        if let Some(levels) = multi.as_deref().filter(|_| !s.is_zero()) {
            let (legs, errors) = split_tps(m, levels, s, is_buy);
            p.errors.extend(errors);
            for l in &legs {
                if wrong_side(l.px, entry, is_buy) {
                    p.errors.push(tr!("TP bei {} liegt auf der falschen Seite des Preises", l.px));
                }
            }
            p.tp_levels = level_previews(&legs, entry, is_buy, p.margin);
            let (pnl, roe) = levels_total(&p.tp_levels);
            if pnl.is_some_and(|x| x > Decimal::ZERO) {
                p.tp_pnl = pnl;
                p.tp_roe = roe;
            }
        }
        if let Some(sl) = p.sl {
            let (pnl, roe) = outcome(entry, sl, szi, p.margin);
            if pnl < Decimal::ZERO {
                p.sl_pnl = Some(pnl);
                p.sl_roe = roe;
            }
        }
        p.reward_risk = reward_risk(p.tp_pnl, p.sl_pnl);
    }
    if let Some(ts) = d.targets.as_ref().filter(|t| !t.is_empty()) {
        if m.kind != MarketKind::Perp || d.reduce_only {
            p.errors.push("Ziele nur beim Eröffnen einer Perp-Position".into());
        }
        if ts.len() > 3 {
            p.errors.push("Höchstens drei Ziele".into());
        }
        if p.sl.is_none() {
            p.errors.push("Bracket braucht einen Stop".into());
        }
        let sum: Decimal = ts.iter().map(|t| t.pct).sum();
        if sum > Decimal::ONE_HUNDRED || ts.iter().any(|t| t.pct <= Decimal::ZERO) {
            p.errors.push("Anteile der Ziele müssen über 0 % liegen und zusammen höchstens 100 % ergeben".into());
        }
        if let Some(r) = fill_ref {
            if ts.iter().any(|t| (is_buy && t.px <= r) || (!is_buy && t.px >= r)) {
                p.errors.push("Ein Ziel liegt auf der falschen Seite des Preises".into());
            }
        }
    }
    let emergency = emergency_for(d, &p, i);
    if let Some(e) = &emergency {
        p.emergency_px = Some(e.px);
        p.emergency_loss_usd = Some(e.loss_usd());
        p.emergency_r = e.r();
        p.liq_gap_pct = plan::liq_gap_pct(e.is_long, e.px, e.liq, e.entry);
        p.warnings.push("Stealth: Stop und Ziel liegen nur lokal, an der Börse liegt der Notfall-Stop".into());
    }
    if p.errors.is_empty() {
        if let Some(limits) = i.limits {
            let ctx = super::risk::Context {
                limits,
                market: m,
                mark: i.mark,
                position: i.position,
                leverage: i.leverage,
                closing: false,
                emergency,
            };
            if let Err(e) = super::risk::check(&ctx, &super::risk::to_checks(d, &p)) {
                p.errors.push(e.to_string());
            }
        }
    }
    p
}

pub fn book_steps(m: &Market, px: Decimal) -> Vec<Decimal> {
    let t = tick_at(m, px);
    let cap = px / dec!(50);
    [1u32, 2, 5, 10, 20, 50, 100, 500, 1000]
        .iter()
        .map(|k| (t * Decimal::from(*k)).normalize())
        .filter(|s| *s <= cap || *s == t)
        .collect()
}
