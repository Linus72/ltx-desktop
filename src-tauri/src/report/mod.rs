pub mod corr;
pub mod monthly;
pub mod tax;

use crate::db::Db;
use crate::market::book::OrderBook;
use crate::market::universe::UniverseService;
use crate::network::Network;
use crate::types::{ExecFillRow, Fill, Market, OrderResult, OrderStatusView};
use rusqlite::{params, OptionalExtension};
use rust_decimal::Decimal;
use serde_json::Value;
use std::sync::{Arc, OnceLock};

static DB: OnceLock<Arc<Db>> = OnceLock::new();

pub fn init(db: Arc<Db>) {
    let _ = DB.set(db);
}

pub(crate) fn db() -> Option<&'static Arc<Db>> {
    DB.get()
}

pub struct Placed {
    pub oid: u64,
    pub is_buy: bool,
    pub kind: String,
    pub reference: Option<Decimal>,
}

pub fn spread_bps(b: &OrderBook) -> Option<Decimal> {
    let (bid, ask) = (b.best_bid()?, b.best_ask()?);
    let mid = (bid + ask) / Decimal::TWO;
    (!mid.is_zero()).then(|| ((ask - bid) / mid * Decimal::from(10_000)).round_dp(2))
}

pub fn placed_from(action: &Value, r: &OrderResult, label: &str, mid: Option<Decimal>) -> Vec<Placed> {
    let orders = action.get("orders").and_then(|o| o.as_array()).cloned().unwrap_or_default();
    r.statuses
        .iter()
        .zip(orders.iter())
        .filter_map(|(s, o)| {
            let oid = match s {
                OrderStatusView::Resting { oid } | OrderStatusView::Filled { oid, .. } if *oid > 0 => *oid,
                _ => return None,
            };
            let is_buy = o.get("b")?.as_bool()?;
            let (kind, reference) = match o.get("t").and_then(|t| t.get("trigger")) {
                Some(t) => {
                    let tp = t.get("tpsl").and_then(|x| x.as_str()) == Some("tp");
                    (if tp { "TP" } else { "Stop" }.to_string(), t.get("triggerPx").and_then(crate::hl::wire::dec))
                }
                None => (label.to_string(), mid),
            };
            Some(Placed { oid, is_buy, kind, reference })
        })
        .collect()
}

pub fn record(net: Network, account: &str, m: &Market, placed: &[Placed], spread: Option<Decimal>, sent_at: i64) {
    let Some(db) = db() else { return };
    let acc = account.to_lowercase();
    let res = db.with(|c| {
        for p in placed {
            c.execute(
                "INSERT OR REPLACE INTO exec_records (net, account, oid, market_id, coin, kind, is_buy, mid, spread_bps, sent_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    net.as_str(),
                    acc,
                    p.oid as i64,
                    m.id,
                    m.coin,
                    p.kind,
                    p.is_buy,
                    p.reference.map(|d| d.to_string()),
                    spread.map(|d| d.to_string()),
                    sent_at
                ],
            )?;
            let early: Vec<(i64, i64, bool, String, String)> = {
                let mut q = c.prepare("SELECT tid, time, is_buy, px, sz FROM exec_fills WHERE net = ?1 AND account = ?2 AND oid = ?3 AND kind = 'Extern'")?;
                let rows = q.query_map(params![net.as_str(), acc, p.oid as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?;
                rows.collect::<std::result::Result<_, _>>()?
            };
            for (tid, time, is_buy, px, sz) in early {
                let reference = p.reference.filter(|x| !x.is_zero());
                let slip = match (reference, px.parse::<Decimal>(), sz.parse::<Decimal>()) {
                    (Some(rf), Ok(px), Ok(sz)) => Some(slippage(is_buy, px, rf, sz)),
                    _ => None,
                };
                c.execute(
                    "UPDATE exec_fills SET kind = ?1, reference = ?2, spread_bps = ?3, slip_bps = ?4, slip_usd = ?5, delay_ms = ?6 WHERE net = ?7 AND account = ?8 AND tid = ?9 AND time = ?10",
                    params![
                        p.kind,
                        reference.map(|d| d.to_string()),
                        spread.map(|d| d.to_string()),
                        slip.map(|x| x.0.to_string()),
                        slip.map(|x| x.1.to_string()),
                        (time - sent_at).max(0),
                        net.as_str(),
                        acc,
                        tid,
                        time
                    ],
                )?;
            }
        }
        Ok(())
    });
    if let Err(e) = res {
        tracing::warn!(%e, "Ausführungsdaten nicht gespeichert");
    }
}

fn opt_dec(s: Option<String>) -> Option<Decimal> {
    s.and_then(|x| x.parse().ok())
}

pub fn on_fills(net: Network, account: &str, fills: &[Fill], uni: &UniverseService) {
    let Some(db) = db() else { return };
    let acc = account.to_lowercase();
    let res = db.with(|c| {
        for f in fills {
            let rec: Option<(String, Option<String>, Option<String>, i64)> = c
                .query_row(
                    "SELECT kind, mid, spread_bps, sent_at FROM exec_records WHERE net = ?1 AND account = ?2 AND oid = ?3",
                    params![net.as_str(), acc, f.oid as i64],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?;
            let base = f.market_id.as_deref().and_then(|id| uni.market(id)).map(|m| m.base);
            let fee_usd = if base.as_deref() == Some(f.fee_token.as_str()) { f.fee * f.px } else { f.fee };
            let reference = rec.as_ref().and_then(|r| opt_dec(r.1.clone())).filter(|x| !x.is_zero());
            let slip = reference.map(|rf| slippage(f.is_buy, f.px, rf, f.sz));
            let slip_bps = slip.map(|s| s.0);
            let slip_usd = slip.map(|s| s.1);
            let delay = rec.as_ref().map(|r| (f.time - r.3).max(0));
            let kind = rec.as_ref().map(|r| r.0.clone()).unwrap_or_else(|| "Extern".into());
            c.execute(
                "INSERT OR IGNORE INTO exec_fills (net, account, tid, time, oid, market_id, coin, kind, is_buy, px, sz, notional, crossed, fee_usd, reference, spread_bps, slip_bps, slip_usd, delay_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
                params![
                    net.as_str(),
                    acc,
                    f.tid as i64,
                    f.time,
                    f.oid as i64,
                    f.market_id,
                    f.coin,
                    kind,
                    f.is_buy,
                    f.px.to_string(),
                    f.sz.to_string(),
                    f.notional.to_string(),
                    f.crossed,
                    fee_usd.round_dp(6).to_string(),
                    reference.map(|d| d.to_string()),
                    rec.as_ref().and_then(|r| r.2.clone()),
                    slip_bps.map(|d| d.to_string()),
                    slip_usd.map(|d| d.to_string()),
                    delay
                ],
            )?;
        }
        Ok(())
    });
    if let Err(e) = res {
        tracing::warn!(%e, "Fills nicht ausgewertet");
    }
}

pub fn fills_between(net: Network, account: &str, from: i64, to: i64) -> Vec<ExecFillRow> {
    let Some(db) = db() else { return vec![] };
    db.with(|c| {
        let mut st = c.prepare(
            "SELECT tid, time, oid, market_id, coin, kind, is_buy, px, sz, notional, crossed, fee_usd, reference, spread_bps, slip_bps, slip_usd, delay_ms FROM exec_fills WHERE net = ?1 AND account = ?2 AND time >= ?3 AND time < ?4 ORDER BY time DESC",
        )?;
        let rows = st
            .query_map(params![net.as_str(), account.to_lowercase(), from, to], |r| {
                let d = |i: usize| -> rusqlite::Result<Decimal> { Ok(r.get::<_, String>(i)?.parse().unwrap_or_default()) };
                Ok(ExecFillRow {
                    tid: r.get::<_, i64>(0)? as u64,
                    time: r.get(1)?,
                    oid: r.get::<_, i64>(2)? as u64,
                    market_id: r.get(3)?,
                    coin: r.get(4)?,
                    kind: r.get(5)?,
                    is_buy: r.get(6)?,
                    px: d(7)?,
                    sz: d(8)?,
                    notional: d(9)?,
                    maker: !r.get::<_, bool>(10)?,
                    fee_usd: d(11)?,
                    reference: opt_dec(r.get(12)?),
                    spread_bps: opt_dec(r.get(13)?),
                    slip_bps: opt_dec(r.get(14)?),
                    slip_usd: opt_dec(r.get(15)?),
                    delay_ms: r.get(16)?,
                })
            })?
            .filter_map(|x| x.ok())
            .collect::<Vec<_>>();
        Ok(rows)
    })
    .unwrap_or_default()
}

pub(crate) fn slippage(is_buy: bool, px: Decimal, reference: Decimal, sz: Decimal) -> (Decimal, Decimal) {
    let worse = if is_buy { px - reference } else { reference - px };
    ((worse / reference * Decimal::from(10_000)).round_dp(2), (worse * sz).round_dp(4))
}
