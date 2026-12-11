use crate::types::{Candle, CmpOp, ScreenerCol, ScreenerCond, ScreenerRow};
use rust_decimal::Decimal;
use std::collections::VecDeque;

pub const FINE_MS: i64 = 10_000;
pub const MINUTE_MS: i64 = 60_000;
pub const HOUR_MS: i64 = 3_600_000;
const FINE_KEEP_MS: i64 = 7 * MINUTE_MS;
const MINUTE_KEEP_MS: i64 = 25 * HOUR_MS;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub t: i64,
    pub px: Decimal,
    pub vlm: Option<Decimal>,
    pub oi: Option<Decimal>,
}

#[derive(Debug, Default, Clone)]
pub struct Buf {
    pub fine: VecDeque<Sample>,
    pub minute: VecDeque<Sample>,
}

impl Buf {
    pub fn push(&mut self, s: Sample) {
        if self.fine.back().map(|b| s.t - b.t >= FINE_MS).unwrap_or(true) {
            self.fine.push_back(s);
            while self.fine.front().map(|f| s.t - f.t > FINE_KEEP_MS).unwrap_or(false) {
                self.fine.pop_front();
            }
        }
        if self.minute.back().map(|b| s.t - b.t >= MINUTE_MS).unwrap_or(true) {
            self.minute.push_back(s);
            while self.minute.front().map(|f| s.t - f.t > MINUTE_KEEP_MS).unwrap_or(false) {
                self.minute.pop_front();
            }
        }
    }

    /// Letzte Probe zum Zeitpunkt `t` oder davor, höchstens `tolerance` ms älter.
    pub fn at(&self, t: i64, fine: bool, tolerance: i64) -> Option<&Sample> {
        let q = if fine { &self.fine } else { &self.minute };
        q.iter().rev().find(|s| s.t <= t).filter(|s| t - s.t <= tolerance)
    }
}

pub fn pct(now: Decimal, then: Decimal) -> Option<Decimal> {
    (!then.is_zero()).then(|| ((now - then) / then * Decimal::ONE_HUNDRED).round_dp(2))
}

/// Änderung über `window` ms: bis 6 Minuten aus dem 10-s-Puffer, sonst aus den Minutenproben.
pub fn change(buf: &Buf, px: Decimal, now: i64, window: i64) -> Option<Decimal> {
    let fine = window <= 6 * MINUTE_MS;
    let tol = if fine { 2 * FINE_MS } else { 2 * MINUTE_MS };
    pct(px, buf.at(now - window, fine, tol)?.px)
}

pub fn oi_change(buf: &Buf, oi: Decimal, now: i64) -> Option<Decimal> {
    pct(oi, buf.at(now - HOUR_MS, false, 2 * MINUTE_MS)?.oi?)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Range {
    pub high: Option<Decimal>,
    pub low: Option<Decimal>,
    pub high_prev: Option<Decimal>,
    pub low_prev: Option<Decimal>,
}

/// 24-h-Hoch und -Tief aus 1-h-Kerzen, erweitert um Live-Preise; `prev` ohne die laufende Stunde.
pub fn range24(c: &[Candle], live: &[Decimal], now: i64) -> Range {
    let hour = now - now.rem_euclid(HOUR_MS);
    let day: Vec<&Candle> = c.iter().filter(|x| x.t >= hour - 23 * HOUR_MS).collect();
    let prev: Vec<&Candle> = c.iter().filter(|x| x.t < hour && x.t >= hour - 24 * HOUR_MS).collect();
    let mut r = Range {
        high: day.iter().map(|x| x.h).max(),
        low: day.iter().map(|x| x.l).min(),
        high_prev: prev.iter().map(|x| x.h).max(),
        low_prev: prev.iter().map(|x| x.l).min(),
    };
    if r.high.is_some() {
        for p in live {
            r.high = r.high.max(Some(*p));
            r.low = r.low.map(|l| l.min(*p));
        }
    }
    r
}

/// Volumen der laufenden Stunde (Basis) / Schnitt der 20 Stunden davor.
pub fn rel_vol(c: &[Candle], now: i64, extra_base: Decimal) -> Option<Decimal> {
    let hour = now - now.rem_euclid(HOUR_MS);
    let cur = c.iter().find(|x| x.t == hour).map(|x| x.v).unwrap_or_default() + extra_base.max(Decimal::ZERO);
    let prior: Vec<Decimal> = c.iter().filter(|x| x.t < hour).rev().take(20).map(|x| x.v).collect();
    if prior.len() < 5 {
        return None;
    }
    let avg = prior.iter().copied().sum::<Decimal>() / Decimal::from(prior.len() as u64);
    (!avg.is_zero()).then(|| (cur / avg).round_dp(2))
}

pub fn value(r: &ScreenerRow, col: ScreenerCol) -> Option<Decimal> {
    let flag = |b: bool| Some(if b { Decimal::ONE } else { Decimal::ZERO });
    match col {
        ScreenerCol::Px => r.px,
        ScreenerCol::Chg5m => r.chg5m,
        ScreenerCol::Chg1h => r.chg1h,
        ScreenerCol::Chg24h => r.chg24h,
        ScreenerCol::Vol24h => r.vol24h,
        ScreenerCol::RelVol => r.rel_vol,
        ScreenerCol::Funding => r.funding,
        ScreenerCol::FundingAbs => r.funding.map(|f| f.abs()),
        ScreenerCol::FundingPred => r.funding_pred,
        ScreenerCol::OiUsd => r.oi_usd,
        ScreenerCol::OiChg1h => r.oi_chg1h,
        ScreenerCol::DistHighPct => r.dist_high_pct,
        ScreenerCol::DistLowPct => r.dist_low_pct,
        ScreenerCol::MarkOraclePct => r.mark_oracle_pct,
        ScreenerCol::MaxLev => r.max_lev.map(Decimal::from),
        ScreenerCol::New => flag(r.is_new),
        ScreenerCol::Breakout => flag(r.breakout),
    }
}

pub fn matches(r: &ScreenerRow, conds: &[ScreenerCond]) -> bool {
    !conds.is_empty()
        && conds.iter().all(|c| {
            value(r, c.col)
                .map(|v| match c.op {
                    CmpOp::Gt => v > c.value,
                    CmpOp::Gte => v >= c.value,
                    CmpOp::Lt => v < c.value,
                    CmpOp::Lte => v <= c.value,
                })
                .unwrap_or(false)
        })
}
