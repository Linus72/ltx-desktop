use crate::error::Result;
use crate::hl::outcomes;
use crate::market::universe::now_ms;
use crate::state::AppState;
use crate::types::{OutcomeBook, OutcomePosition, OutcomeRow, OutcomeSide};
use parking_lot::Mutex;
use rust_decimal::Decimal;
use serde_json::Value;
use std::collections::HashMap;

const META_TTL_MS: i64 = 5 * 60_000;

static META: Mutex<Option<(i64, crate::network::Network, Value)>> = Mutex::new(None);

async fn meta(st: &AppState) -> Result<Value> {
    let core = st.core();
    let now = now_ms();
    if let Some((at, net, v)) = META.lock().as_ref() {
        if *net == core.net && now - at < META_TTL_MS {
            return Ok(v.clone());
        }
    }
    let v = core.hl.info.info("outcomeMeta").await?;
    *META.lock() = Some((now, core.net, v.clone()));
    Ok(v)
}

pub async fn book(st: &AppState) -> Result<OutcomeBook> {
    let core = st.core();
    let m = meta(st).await?;
    let questions = outcomes::questions_by_outcome(&m);
    let mut rows = Vec::new();
    for x in m.get("outcomes").and_then(|a| a.as_array()).into_iter().flatten() {
        let Some(id) = x.get("outcome").and_then(|v| v.as_u64()) else { continue };
        let q = questions.get(&id);
        let (title, side0) = outcomes::label(x, q);
        let side1 = outcomes::second_side(x, &side0);
        let enc = id * 10;
        let ctx = core.universe.ctx(&format!("outcome:#{enc}"));
        let px0 = ctx.as_ref().and_then(|c| c.mid_px.or(c.mark_px));
        let px1 = px0.map(|p| Decimal::ONE - p);
        let pct = |p: Option<Decimal>| p.map(|v| (v * Decimal::ONE_HUNDRED).round_dp(1));
        rows.push(OutcomeRow {
            outcome: id,
            title,
            venue: x.get("venue").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            quote: x.get("quoteToken").and_then(|v| v.as_str()).unwrap_or("USDC").to_string(),
            expiry: outcomes::expiry(x, q),
            sides: vec![
                OutcomeSide { name: side0, coin: format!("#{enc}"), px: px0, prob_pct: pct(px0), derived: false },
                OutcomeSide { name: side1, coin: format!("#{}", enc + 1), px: px1, prob_pct: pct(px1), derived: true },
            ],
            volume: ctx.and_then(|c| c.day_ntl_vlm),
        });
    }
    rows.sort_by_key(|r| (r.expiry.unwrap_or(i64::MAX), r.outcome));
    let by_id: HashMap<u64, &OutcomeRow> = rows.iter().map(|r| (r.outcome, r)).collect();
    let snap = st.accounts.snapshot.read();
    let positions = snap
        .balances
        .iter()
        .filter(|b| b.coin.starts_with('+') && !b.total.is_zero())
        .filter_map(|b| {
            let enc: u64 = b.coin[1..].parse().ok()?;
            let (id, side) = (enc / 10, (enc % 10) as u8);
            let row = by_id.get(&id);
            let s = row.and_then(|r| r.sides.get(side as usize));
            let px = s.and_then(|s| s.px);
            Some(OutcomePosition {
                token: b.coin.clone(),
                outcome: id,
                side,
                title: row.map(|r| r.title.clone()).unwrap_or_else(|| format!("Outcome {id}")),
                side_name: s.map(|s| s.name.clone()).unwrap_or_else(|| crate::tr!("Seite {}", side)),
                size: b.total,
                px,
                value: px.map(|p| (p * b.total).round_dp(2)),
                cost: (!b.entry_ntl.is_zero()).then_some(b.entry_ntl),
            })
        })
        .collect();
    Ok(OutcomeBook {
        rows,
        positions,
        trading_locked: true,
        note: crate::tr!("Senden gesperrt: Die Hyperliquid-Doku nennt keine Tick- und Lot-Regeln für Outcomes."),
    })
}
