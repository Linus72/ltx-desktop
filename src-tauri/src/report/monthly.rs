use crate::account::history;
use crate::error::{AppError, Result};
use crate::hl::Hyperliquid;
use crate::market::universe::UniverseService;
use crate::network::Network;
use crate::tr;
use crate::types::{ExecBucket, ExecFillRow, ExecReport};
use chrono::{Datelike, Local, NaiveDate, TimeZone, Timelike};
use rust_decimal::Decimal;
use std::collections::BTreeMap;

const MAX_ROWS: usize = 500;

#[derive(Default)]
struct Acc {
    fills: u32,
    notional: Decimal,
    fees: Decimal,
    funding: Option<Decimal>,
    slip_usd: Decimal,
    slip_w: Decimal,
    slip_n: Decimal,
    maker_n: Decimal,
    delay_sum: i64,
    delay_n: i64,
}

impl Acc {
    fn fill(&mut self, f: &ExecFillRow) {
        self.fills += 1;
        self.notional += f.notional;
        self.fees += f.fee_usd;
        if f.maker {
            self.maker_n += f.notional;
        }
        if let Some(b) = f.slip_bps {
            self.slip_w += b * f.notional;
            self.slip_n += f.notional;
        }
        if let Some(u) = f.slip_usd {
            self.slip_usd += u;
        }
        if let Some(d) = f.delay_ms {
            self.delay_sum += d;
            self.delay_n += 1;
        }
    }

    fn funding(&mut self, usd: Decimal) {
        self.funding = Some(self.funding.unwrap_or_default() + usd);
    }

    fn done(self, key: String, label: String) -> ExecBucket {
        ExecBucket {
            key,
            label,
            fills: self.fills,
            notional: self.notional.round_dp(2),
            fees: self.fees.round_dp(4),
            funding: self.funding.map(|x| x.round_dp(4)),
            slip_usd: self.slip_usd.round_dp(4),
            slip_bps: (!self.slip_n.is_zero()).then(|| (self.slip_w / self.slip_n).round_dp(2)),
            maker_pct: (!self.notional.is_zero()).then(|| (self.maker_n / self.notional * Decimal::ONE_HUNDRED).round_dp(1)),
            delay_ms: (self.delay_n > 0).then(|| self.delay_sum / self.delay_n),
        }
    }
}

pub fn month_bounds(month: &str) -> Result<(i64, i64)> {
    let bad = || AppError::Invalid(tr!("Monat {} ungültig (JJJJ-MM)", month));
    let (y, m) = month.split_once('-').ok_or_else(bad)?;
    let (y, m): (i32, u32) = (y.parse().map_err(|_| bad())?, m.parse().map_err(|_| bad())?);
    let first = NaiveDate::from_ymd_opt(y, m, 1).ok_or_else(bad)?;
    let next = if m == 12 { NaiveDate::from_ymd_opt(y + 1, 1, 1) } else { NaiveDate::from_ymd_opt(y, m + 1, 1) }.ok_or_else(bad)?;
    let at = |d: NaiveDate| Local.from_local_datetime(&d.and_hms_opt(0, 0, 0)?).earliest().map(|t| t.timestamp_millis());
    Ok((at(first).ok_or_else(bad)?, at(next).ok_or_else(bad)?))
}

pub fn current_month() -> String {
    let n = Local::now();
    format!("{:04}-{:02}", n.year(), n.month())
}

fn kind_label(k: &str) -> String {
    match k {
        "Schließen" => tr!("Schließen"),
        "Umkehren" => tr!("Umkehren"),
        "Extern" => tr!("Extern"),
        _ => k.to_string(),
    }
}

fn hour_of(ms: i64) -> u32 {
    Local.timestamp_millis_opt(ms).single().map(|t| t.hour()).unwrap_or(0)
}

pub async fn build(hl: &Hyperliquid, uni: &UniverseService, net: Network, user: &str, month: &str) -> Result<ExecReport> {
    let (from, to) = month_bounds(month)?;
    let fills = super::fills_between(net, user, from, to);
    let (fundings, funding_error) = match history::funding(hl, user, from, to - 1).await {
        Ok(f) => (f, None),
        Err(e) => (vec![], Some(e.to_string())),
    };
    let label_of = |id: &Option<String>, coin: &str| id.as_deref().and_then(|i| uni.market(i)).map(|m| m.display).unwrap_or_else(|| coin.to_string());
    let mut total = Acc::default();
    let mut markets: BTreeMap<String, (String, Acc)> = BTreeMap::new();
    let mut kinds: BTreeMap<String, Acc> = BTreeMap::new();
    let mut hours: BTreeMap<u32, Acc> = BTreeMap::new();
    for f in &fills {
        total.fill(f);
        let key = f.market_id.clone().unwrap_or_else(|| f.coin.clone());
        markets.entry(key).or_insert_with(|| (label_of(&f.market_id, &f.coin), Acc::default())).1.fill(f);
        kinds.entry(f.kind.clone()).or_default().fill(f);
        hours.entry(hour_of(f.time)).or_default().fill(f);
    }
    for p in &fundings {
        total.funding(p.usdc);
        let id = uni.market_by_coin(&p.coin).map(|m| m.id);
        let key = id.clone().unwrap_or_else(|| p.coin.clone());
        markets.entry(key).or_insert_with(|| (label_of(&id, &p.coin), Acc::default())).1.funding(p.usdc);
        hours.entry(hour_of(p.time)).or_default().funding(p.usdc);
    }
    let mut by_market: Vec<ExecBucket> = markets.into_iter().map(|(k, (l, a))| a.done(k, l)).collect();
    by_market.sort_by_key(|b| std::cmp::Reverse(b.notional));
    let mut by_kind: Vec<ExecBucket> = kinds.into_iter().map(|(k, a)| a.done(k.clone(), kind_label(&k))).collect();
    by_kind.sort_by_key(|b| std::cmp::Reverse(b.notional));
    let by_hour = hours.into_iter().map(|(h, a)| a.done(h.to_string(), format!("{h:02}:00"))).collect();
    let fills_total = fills.len() as u32;
    Ok(ExecReport {
        month: month.to_string(),
        from,
        to,
        total: total.done("total".into(), tr!("Gesamt")),
        by_market,
        by_kind,
        by_hour,
        fills: fills.into_iter().take(MAX_ROWS).collect(),
        fills_total,
        funding_error,
    })
}
