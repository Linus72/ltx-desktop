//! Reine Logik der Positionspläne: Auslösen, Notfall-Stop, Liquidationsabstand, nur enger.
use crate::types::{Candle, OpenOrder, PositionPlan};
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

/// Notfall-Stop in groben Stufen: erst ab Einstand, dann nur bei mindestens 1 R Verbesserung.
pub fn emergency_step(is_long: bool, entry: Decimal, local: Decimal, current: Decimal, gap: Decimal, r: Decimal) -> Option<Decimal> {
    let at_be = if is_long { local >= entry } else { local <= entry };
    if !at_be || r <= Decimal::ZERO {
        return None;
    }
    let cand = if is_long { local - gap } else { local + gap };
    let better = if is_long { cand - current } else { current - cand };
    (better >= r && cand > Decimal::ZERO).then_some(cand)
}

/// Einstand mit Puffer in bps für Gebühren.
pub fn breakeven_px(is_long: bool, entry: Decimal, buffer_bps: Decimal) -> Decimal {
    let f = buffer_bps / Decimal::from(10_000);
    if is_long {
        entry * (Decimal::ONE + f)
    } else {
        entry * (Decimal::ONE - f)
    }
}

/// ATR nach Wilder über abgeschlossene Kerzen.
pub fn atr(c: &[Candle], n: usize) -> Option<Decimal> {
    if n == 0 || c.len() < n + 1 {
        return None;
    }
    let trs: Vec<Decimal> = c
        .windows(2)
        .map(|w| {
            let (p, x) = (&w[0], &w[1]);
            (x.h - x.l).max((x.h - p.c).abs()).max((x.l - p.c).abs())
        })
        .collect();
    let nd = Decimal::from(n as u64);
    let mut a = trs[..n].iter().copied().sum::<Decimal>() / nd;
    for tr in &trs[n..] {
        a = (a * (nd - Decimal::ONE) + tr) / nd;
    }
    Some(a)
}

/// Letztes Swing-Tief (Long) bzw. -Hoch (Short) der letzten `n` Kerzen.
pub fn swing(c: &[Candle], n: usize, is_long: bool) -> Option<Decimal> {
    if n == 0 || c.len() < n {
        return None;
    }
    let w = &c[c.len() - n..];
    if is_long {
        w.iter().map(|x| x.l).min()
    } else {
        w.iter().map(|x| x.h).max()
    }
}

/// Bester Preis seit Start des Trailings.
pub fn better(is_long: bool, best: Option<Decimal>, px: Decimal) -> Decimal {
    match best {
        Some(b) if (is_long && b >= px) || (!is_long && b <= px) => b,
        _ => px,
    }
}

pub fn trail_from(is_long: bool, best: Decimal, dist: Decimal) -> Decimal {
    if is_long {
        best - dist
    } else {
        best + dist
    }
}
