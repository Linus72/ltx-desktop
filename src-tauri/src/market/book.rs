use crate::types::{BookLevel, BookView};
use rust_decimal::Decimal;
use std::cmp::Reverse;
use std::collections::BTreeMap;

#[derive(Default, Clone)]
pub struct OrderBook {
    bids: BTreeMap<Reverse<Decimal>, (Decimal, u32)>,
    asks: BTreeMap<Decimal, (Decimal, u32)>,
    pub time: i64,
    pub ready: bool,
}

pub struct RawLevel {
    pub px: Decimal,
    pub sz: Decimal,
    pub n: u32,
}

impl OrderBook {
    pub fn clear(&mut self) {
        self.bids.clear();
        self.asks.clear();
        self.ready = false;
    }

    pub fn snapshot(&mut self, bids: Vec<RawLevel>, asks: Vec<RawLevel>, time: i64) {
        self.bids.clear();
        self.asks.clear();
        for l in bids {
            if !l.sz.is_zero() {
                self.bids.insert(Reverse(l.px), (l.sz, l.n));
            }
        }
        for l in asks {
            if !l.sz.is_zero() {
                self.asks.insert(l.px, (l.sz, l.n));
            }
        }
        self.time = time;
        self.ready = true;
    }

    pub fn set(&mut self, is_bid: bool, l: RawLevel) {
        if is_bid {
            if l.sz.is_zero() {
                self.bids.remove(&Reverse(l.px));
            } else {
                self.bids.insert(Reverse(l.px), (l.sz, l.n));
            }
        } else if l.sz.is_zero() {
            self.asks.remove(&l.px);
        } else {
            self.asks.insert(l.px, (l.sz, l.n));
        }
    }

    pub fn remove_indexes(&mut self, is_bid: bool, idx: &[usize]) {
        if idx.is_empty() {
            return;
        }
        if is_bid {
            let keys: Vec<_> = self.bids.keys().enumerate().filter(|(i, _)| idx.contains(i)).map(|(_, k)| *k).collect();
            for k in keys {
                self.bids.remove(&k);
            }
        } else {
            let keys: Vec<_> = self.asks.keys().enumerate().filter(|(i, _)| idx.contains(i)).map(|(_, k)| *k).collect();
            for k in keys {
                self.asks.remove(&k);
            }
        }
    }

    pub fn upsert(&mut self, is_bid: bool, px: Decimal, sz: Decimal) {
        if sz.is_zero() {
            self.set(is_bid, RawLevel { px, sz, n: 0 });
            return;
        }
        if is_bid {
            let n = self.bids.get(&Reverse(px)).map(|l| l.1).unwrap_or(0);
            self.bids.insert(Reverse(px), (sz, n));
        } else {
            let n = self.asks.get(&px).map(|l| l.1).unwrap_or(0);
            self.asks.insert(px, (sz, n));
        }
    }

    pub fn best_bid(&self) -> Option<Decimal> {
        self.bids.keys().next().map(|r| r.0)
    }

    pub fn best_ask(&self) -> Option<Decimal> {
        self.asks.keys().next().copied()
    }

    pub fn mid(&self) -> Option<Decimal> {
        Some((self.best_bid()? + self.best_ask()?) / Decimal::TWO)
    }

    pub fn sweep(&self, is_buy: bool, sz: Decimal) -> Option<(Decimal, Decimal)> {
        let mut left = sz;
        let mut cost = Decimal::ZERO;
        let mut last = None;
        let mut take = |px: Decimal, lsz: Decimal| {
            let t = left.min(lsz);
            cost += t * px;
            left -= t;
            last = Some(px);
            left.is_zero()
        };
        if is_buy {
            for (px, (lsz, _)) in &self.asks {
                if take(*px, *lsz) {
                    break;
                }
            }
        } else {
            for (Reverse(px), (lsz, _)) in &self.bids {
                if take(*px, *lsz) {
                    break;
                }
            }
        }
        let filled = sz - left;
        if filled.is_zero() {
            return None;
        }
        Some((cost / filled, last?))
    }

    pub fn view(&self, depth: usize, step: Decimal) -> BookView {
        let group = |px: Decimal, up: bool| -> Decimal {
            if step.is_zero() {
                return px;
            }
            let q = px / step;
            let q = if up { q.ceil() } else { q.floor() };
            (q * step).normalize()
        };
        let mut bids: Vec<BookLevel> = Vec::with_capacity(depth);
        let mut cum = Decimal::ZERO;
        for (Reverse(px), (sz, n)) in &self.bids {
            let g = group(*px, false);
            cum += *sz;
            match bids.last_mut() {
                Some(last) if last.px == g => {
                    last.sz += *sz;
                    last.n += *n;
                    last.cum = cum;
                }
                _ => {
                    if bids.len() == depth {
                        break;
                    }
                    bids.push(BookLevel { px: g, sz: *sz, cum, n: *n });
                }
            }
        }
        let mut asks: Vec<BookLevel> = Vec::with_capacity(depth);
        cum = Decimal::ZERO;
        for (px, (sz, n)) in &self.asks {
            let g = group(*px, true);
            cum += *sz;
            match asks.last_mut() {
                Some(last) if last.px == g => {
                    last.sz += *sz;
                    last.n += *n;
                    last.cum = cum;
                }
                _ => {
                    if asks.len() == depth {
                        break;
                    }
                    asks.push(BookLevel { px: g, sz: *sz, cum, n: *n });
                }
            }
        }
        let (bb, ba) = (self.best_bid(), self.best_ask());
        let spread = match (bb, ba) {
            (Some(b), Some(a)) => Some(a - b),
            _ => None,
        };
        let mid = self.mid();
        let spread_pct = match (spread, mid) {
            (Some(s), Some(m)) if !m.is_zero() => Some((s / m * Decimal::ONE_HUNDRED).round_dp(4)),
            _ => None,
        };
        BookView { bids, asks, spread, spread_pct, mid, step, time: self.time }
    }
}
