//! Reine Logik der Positionspläne: Auslösen, Notfall-Stop, Liquidationsabstand, nur enger.
use crate::types::{OpenOrder, PositionPlan};
use rust_decimal::Decimal;

/// Börsen-Stops, die eine Position schließen (Trigger, reduce-only, Gegenseite, Stop-Typ).
pub fn closing_stops<'a>(orders: &'a [OpenOrder], coin: &'a str, is_long: bool) -> impl Iterator<Item = &'a OpenOrder> + 'a {
    orders
        .iter()
        .filter(move |o| o.coin == coin && o.is_trigger && o.reduce_only && o.is_buy != is_long && o.order_type.contains("Stop"))
}

pub fn has_exchange_stop(orders: &[OpenOrder], coin: &str, is_long: bool) -> bool {
    closing_stops(orders, coin, is_long).next().is_some()
}

pub fn stop_hit(is_long: bool, stop: Decimal, px: Decimal) -> bool {
    if is_long {
        px <= stop
    } else {
        px >= stop
    }
}

pub fn target_hit(is_long: bool, target: Decimal, px: Decimal) -> bool {
    if is_long {
        px >= target
    } else {
        px <= target
    }
}

/// Notfall-Stop im `factor`-fachen Abstand Einstieg–Stop.
pub fn emergency_px(is_long: bool, entry: Decimal, stop: Decimal, factor: Decimal) -> Option<Decimal> {
    let dist = (entry - stop).abs() * factor.max(Decimal::ONE);
    if dist.is_zero() {
        return None;
    }
    let px = if is_long { entry - dist } else { entry + dist };
    (px > Decimal::ZERO).then_some(px)
}

/// Liegt der Notfall-Stop mindestens `gap_pct` % des Einstiegs vor der Liquidation?
pub fn liq_gap_ok(is_long: bool, emergency: Decimal, liq: Option<Decimal>, entry: Decimal, gap_pct: Decimal) -> bool {
    let Some(liq) = liq.filter(|l| *l > Decimal::ZERO) else { return true };
    let need = entry * gap_pct / Decimal::ONE_HUNDRED;
    if is_long {
        emergency - liq >= need
    } else {
        liq - emergency >= need
    }
}

/// Abstand Notfall-Stop zur Liquidation in Prozent des Einstiegs.
pub fn liq_gap_pct(is_long: bool, emergency: Decimal, liq: Option<Decimal>, entry: Decimal) -> Option<Decimal> {
    let liq = liq.filter(|l| *l > Decimal::ZERO)?;
    if entry.is_zero() {
        return None;
    }
    let gap = if is_long { emergency - liq } else { liq - emergency };
    Some((gap / entry * Decimal::ONE_HUNDRED).round_dp(2))
}

/// Verlust bis zum Preis `px` bei Größe `size`.
pub fn loss_at(is_long: bool, entry: Decimal, px: Decimal, size: Decimal) -> Decimal {
    let d = if is_long { entry - px } else { px - entry };
    (d * size).max(Decimal::ZERO)
}

/// Nur enger: liefert den neuen Stop nur, wenn er in Gewinnrichtung liegt.
pub fn tighten(is_long: bool, old: Decimal, new: Decimal) -> Option<Decimal> {
    let tighter = if is_long { new > old } else { new < old };
    tighter.then_some(new)
}

/// 1 R eines Plans: Abstand Einstieg–Anfangs-Stop.
pub fn r_distance(p: &PositionPlan) -> Option<Decimal> {
    let e = p.entry?;
    let d = (e - p.initial_stop).abs();
    (!d.is_zero()).then_some(d)
}

/// Aktueller Gewinn in R bei Preis `px`.
pub fn r_multiple(p: &PositionPlan, px: Decimal) -> Option<Decimal> {
    let e = p.entry?;
    let r = r_distance(p)?;
    let gain = if p.is_long { px - e } else { e - px };
    Some(gain / r)
}
