use crate::error::Result;
use crate::hl::wire::dec;
use crate::hl::Hyperliquid;
use crate::market::universe::UniverseService;
use crate::types::{FundingPoint, FundingRow, MarketKind, VenueRate};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use serde_json::json;
use std::collections::HashMap;

fn apr(rate: Decimal, hours: u32) -> Decimal {
    (rate * Decimal::from(24 * 365 / hours) * Decimal::ONE_HUNDRED).round_dp(2)
}

pub async fn rates(hl: &Hyperliquid, uni: &UniverseService) -> Result<Vec<FundingRow>> {
    let pred = hl.info.info("predictedFundings").await.unwrap_or_default();
    let mut venues: HashMap<String, Vec<VenueRate>> = HashMap::new();
    for row in pred.as_array().into_iter().flatten() {
        let (Some(coin), Some(list)) = (row.get(0).and_then(|c| c.as_str()), row.get(1).and_then(|l| l.as_array())) else { continue };
        let v: Vec<VenueRate> = list
            .iter()
            .filter_map(|e| {
                let venue = e.get(0)?.as_str()?.to_string();
                let d = e.get(1)?;
                let rate = d.get("fundingRate").and_then(dec)?;
                let hours = if venue.starts_with("Hl") { 1 } else { 8 };
                Some(VenueRate {
                    apr_pct: apr(rate, hours),
                    next_time: d.get("nextFundingTime").and_then(|t| t.as_i64()),
                    rate,
                    venue,
                })
            })
            .collect();
        venues.insert(coin.to_string(), v);
    }
    let st = uni.state.read();
    let mut out: Vec<FundingRow> = st
        .stored
        .values()
        .filter(|s| s.market.kind == MarketKind::Perp && !s.delisted)
        .map(|s| {
            let ctx = st.ctxs.get(&s.market.id);
            let current = ctx.and_then(|c| c.funding);
            FundingRow {
                market_id: s.market.id.clone(),
                coin: s.market.coin.clone(),
                current_apr_pct: current.map(|r| apr(r, 1)),
                current,
                venues: venues.remove(&s.market.coin).unwrap_or_default(),
            }
        })
        .collect();
    out.sort_by(|a, b| a.coin.cmp(&b.coin));
    Ok(out)
}

pub async fn history(hl: &Hyperliquid, coin: &str, start: i64) -> Result<Vec<FundingPoint>> {
    let v = hl.info.post(json!({ "type": "fundingHistory", "coin": coin, "startTime": start }), 25).await?;
    Ok(v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let rate = dec(p.get("fundingRate")?)?;
            Some(FundingPoint {
                time: p.get("time")?.as_i64()?,
                premium: p.get("premium").and_then(dec).unwrap_or(dec!(0)),
                apr_pct: apr(rate, 1),
                rate,
            })
        })
        .collect())
}
