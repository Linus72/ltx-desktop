use crate::types::{Side, TapeTrade};
use rust_decimal::Decimal;
use std::collections::{HashSet, VecDeque};

pub const TAPE_LEN: usize = 300;

#[derive(Default)]
pub struct Tape {
    pub trades: VecDeque<TapeTrade>,
    seen: HashSet<u64>,
    cvd: Decimal,
}

impl Tape {
    pub fn clear(&mut self) {
        self.trades.clear();
        self.seen.clear();
        self.cvd = Decimal::ZERO;
    }

    pub fn push(&mut self, px: Decimal, sz: Decimal, side: Side, time: i64, tid: u64) -> Option<TapeTrade> {
        if tid != 0 && !self.seen.insert(tid) {
            return None;
        }
        self.cvd += match side {
            Side::Buy => sz,
            Side::Sell => -sz,
        };
        let t = TapeTrade { px, sz, side, time, tid, cvd: self.cvd };
        self.trades.push_front(t.clone());
        while self.trades.len() > TAPE_LEN {
            if let Some(old) = self.trades.pop_back() {
                self.seen.remove(&old.tid);
            }
        }
        Some(t)
    }
}
