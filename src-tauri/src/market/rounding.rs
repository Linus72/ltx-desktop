use crate::types::Market;
use rust_decimal::prelude::*;

pub const MAX_SIG_FIGS: u32 = 5;

fn int_digits(x: Decimal) -> i64 {
    let a = x.abs();
    if a.is_zero() {
        return 1;
    }
    if a >= Decimal::ONE {
        return a.trunc().to_string().trim_start_matches('-').len() as i64;
    }
    let mut e = 0i64;
    let mut v = a;
    while v < Decimal::ONE {
        v *= Decimal::TEN;
        e -= 1;
    }
    e + 1
}

pub fn round_px(m: &Market, px: Decimal, mode: RoundingStrategy) -> Decimal {
    if px.is_zero() {
        return px;
    }
    if px.fract().is_zero() {
        return px.normalize();
    }
    let sig_dp = (MAX_SIG_FIGS as i64 - int_digits(px)).max(0) as u32;
    let dp = sig_dp.min(m.px_decimals);

    px.round_dp_with_strategy(dp, mode).normalize()
}

pub fn round_px_nearest(m: &Market, px: Decimal) -> Decimal {
    round_px(m, px, RoundingStrategy::MidpointNearestEven)
}

pub fn round_sz(m: &Market, sz: Decimal) -> Decimal {
    sz.round_dp_with_strategy(m.sz_decimals, RoundingStrategy::ToZero).normalize()
}

pub fn tick_at(m: &Market, px: Decimal) -> Decimal {
    let sig_dp = (MAX_SIG_FIGS as i64 - int_digits(px)).max(0) as u32;
    let dp = sig_dp.min(m.px_decimals);
    Decimal::new(1, dp)
}

pub fn lot(m: &Market) -> Decimal {
    Decimal::new(1, m.sz_decimals)
}

pub fn to_wire(x: Decimal) -> String {
    let n = x.normalize();
    if n.is_zero() {
        "0".into()
    } else {
        n.to_string()
    }
}
