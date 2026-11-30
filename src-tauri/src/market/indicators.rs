use crate::tr;
use crate::types::{Candle, IndicatorLine, IndicatorOut, IndicatorSpec};
use rust_decimal::prelude::*;

fn closes(c: &[Candle]) -> Vec<Decimal> {
    c.iter().map(|k| k.c).collect()
}

fn sma(v: &[Decimal], n: usize) -> Vec<Option<Decimal>> {
    let mut out = vec![None; v.len()];
    if n == 0 {
        return out;
    }
    let mut sum = Decimal::ZERO;
    for i in 0..v.len() {
        sum += v[i];
        if i >= n {
            sum -= v[i - n];
        }
        if i + 1 >= n {
            out[i] = Some(sum / Decimal::from(n));
        }
    }
    out
}

fn ema(v: &[Decimal], n: usize) -> Vec<Option<Decimal>> {
    let mut out = vec![None; v.len()];
    if n == 0 || v.len() < n {
        return out;
    }
    let k = Decimal::TWO / Decimal::from(n + 1);
    let mut prev = v[..n].iter().copied().sum::<Decimal>() / Decimal::from(n);
    out[n - 1] = Some(prev);
    for i in n..v.len() {
        prev = (v[i] - prev) * k + prev;
        out[i] = Some(prev);
    }
    out
}

fn line(name: &str, c: &[Candle], vals: &[Option<Decimal>]) -> IndicatorLine {
    IndicatorLine {
        name: name.to_string(),
        points: c.iter().zip(vals).filter_map(|(k, v)| v.map(|v| (k.t, v.round_dp(8).normalize()))).collect(),
    }
}

pub fn compute(c: &[Candle], spec: &IndicatorSpec) -> IndicatorOut {
    let p = spec.period.max(1) as usize;
    let cl = closes(c);
    let (pane, lines) = match spec.kind.as_str() {
        "ma" => ("price", vec![line(&format!("MA {p}"), c, &sma(&cl, p))]),
        "ema" => ("price", vec![line(&format!("EMA {p}"), c, &ema(&cl, p))]),
        "vwap" => {
            let mut out = vec![None; c.len()];
            let (mut pv, mut vol, mut day) = (Decimal::ZERO, Decimal::ZERO, -1i64);
            for (i, k) in c.iter().enumerate() {
                let d = k.t / 86_400_000;
                if d != day {
                    day = d;
                    pv = Decimal::ZERO;
                    vol = Decimal::ZERO;
                }
                let typical = (k.h + k.l + k.c) / Decimal::from(3);
                pv += typical * k.v;
                vol += k.v;
                if !vol.is_zero() {
                    out[i] = Some(pv / vol);
                }
            }
            ("price", vec![line("VWAP", c, &out)])
        }
        "bb" => {
            let mult = spec.mult.unwrap_or(Decimal::TWO);
            let mid = sma(&cl, p);
            let mut up = vec![None; c.len()];
            let mut lo = vec![None; c.len()];
            for i in 0..c.len() {
                if let Some(m) = mid[i] {
                    let var: Decimal = cl[i + 1 - p..=i].iter().map(|x| (*x - m) * (*x - m)).sum::<Decimal>() / Decimal::from(p);
                    let sd = var.sqrt().unwrap_or_default();
                    up[i] = Some(m + sd * mult);
                    lo[i] = Some(m - sd * mult);
                }
            }
            ("price", vec![line(&tr!("BB Mitte"), c, &mid), line(&tr!("BB oben"), c, &up), line(&tr!("BB unten"), c, &lo)])
        }
        "rsi" => {
            let mut out = vec![None; c.len()];
            if cl.len() > p {
                let (mut g, mut l) = (Decimal::ZERO, Decimal::ZERO);
                for i in 1..=p {
                    let d = cl[i] - cl[i - 1];
                    if d > Decimal::ZERO { g += d } else { l -= d }
                }
                let n = Decimal::from(p);
                let (mut ag, mut al) = (g / n, l / n);
                let rsi = |ag: Decimal, al: Decimal| {
                    if al.is_zero() { Decimal::ONE_HUNDRED } else { Decimal::ONE_HUNDRED - Decimal::ONE_HUNDRED / (Decimal::ONE + ag / al) }
                };
                out[p] = Some(rsi(ag, al));
                for i in p + 1..cl.len() {
                    let d = cl[i] - cl[i - 1];
                    let (gi, li) = if d > Decimal::ZERO { (d, Decimal::ZERO) } else { (Decimal::ZERO, -d) };
                    ag = (ag * (n - Decimal::ONE) + gi) / n;
                    al = (al * (n - Decimal::ONE) + li) / n;
                    out[i] = Some(rsi(ag, al));
                }
            }
            ("rsi", vec![line(&format!("RSI {p}"), c, &out)])
        }
        "macd" => {
            let fast = ema(&cl, spec.period.max(1) as usize);
            let slow = ema(&cl, spec.period2.unwrap_or(26).max(1) as usize);
            let macd: Vec<Option<Decimal>> = fast.iter().zip(&slow).map(|(f, s)| Some((*f)? - (*s)?)).collect();
            let start = macd.iter().position(|x| x.is_some()).unwrap_or(macd.len());
            let compact: Vec<Decimal> = macd[start..].iter().map(|x| x.unwrap_or_default()).collect();
            let sig_c = ema(&compact, spec.period3.unwrap_or(9).max(1) as usize);
            let mut signal = vec![None; macd.len()];
            for (i, v) in sig_c.into_iter().enumerate() {
                signal[start + i] = v;
            }
            let hist: Vec<Option<Decimal>> = macd.iter().zip(&signal).map(|(m, s)| Some((*m)? - (*s)?)).collect();
            ("macd", vec![line("MACD", c, &macd), line("Signal", c, &signal), line("Histogramm", c, &hist)])
        }
        _ => ("price", vec![]),
    };
    IndicatorOut { id: spec.id.clone(), pane: pane.to_string(), lines }
}
