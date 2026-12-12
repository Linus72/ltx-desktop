use crate::tr;
use super::parse;
use crate::error::Result;
use crate::hl::wire::dec;
use crate::hl::Hyperliquid;
use crate::market::universe::UniverseService;
use crate::types::{Fill, FundingPayment, LedgerEntry, PortfolioPeriod};
use rust_decimal::Decimal;
use serde_json::{json, Value};

fn series(v: Option<&Value>) -> Vec<(i64, Decimal)> {
    v.and_then(|a| a.as_array())
        .map(|a| a.iter().filter_map(|p| Some((p.get(0)?.as_i64()?, dec(p.get(1)?)?))).collect())
        .unwrap_or_default()
}

pub async fn portfolio(hl: &Hyperliquid, user: &str) -> Result<Vec<PortfolioPeriod>> {
    let v = hl.info.post(json!({ "type": "portfolio", "user": user }), 0).await?;
    Ok(v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let name = p.get(0)?.as_str()?.to_string();
            let d = p.get(1)?;
            Some(PortfolioPeriod {
                name,
                account_value: series(d.get("accountValueHistory")),
                pnl: series(d.get("pnlHistory")),
                volume: d.get("vlm").and_then(dec).unwrap_or_default(),
            })
        })
        .collect())
}

async fn paged(hl: &Hyperliquid, ty: &str, user: &str, start: i64, end: i64, cap: usize) -> Result<Vec<Value>> {
    let mut out: Vec<Value> = Vec::new();
    let mut from = start;
    for _ in 0..20 {
        let v = hl.info.post(json!({ "type": ty, "user": user, "startTime": from, "endTime": end }), 25).await?;
        let page: Vec<Value> = v.as_array().cloned().unwrap_or_default();
        let n = page.len();
        let last = page.iter().filter_map(|x| x.get("time").and_then(|t| t.as_i64())).max();
        out.extend(page);
        match last {
            Some(t) if n >= 500 && t > from && out.len() < cap => from = t,
            _ => break,
        }
    }
    Ok(out)
}

pub async fn fills(hl: &Hyperliquid, uni: &UniverseService, user: &str, start: i64, end: i64) -> Result<Vec<Fill>> {
    let raw = paged(hl, "userFillsByTime", user, start, end, 10_000).await?;
    let mut list: Vec<Fill> = raw.iter().filter_map(|f| parse::fill(f, uni)).collect();
    let mut seen = std::collections::HashSet::new();
    list.retain(|f| seen.insert((f.tid, f.oid, f.time)));
    list.sort_by_key(|x| std::cmp::Reverse(x.time));
    Ok(list)
}

pub async fn funding(hl: &Hyperliquid, user: &str, start: i64, end: i64) -> Result<Vec<FundingPayment>> {
    let raw = paged(hl, "userFunding", user, start, end, 10_000).await?;
    let mut list: Vec<FundingPayment> = raw.iter().filter_map(parse::funding).collect();
    let mut seen = std::collections::HashSet::new();
    list.retain(|f| seen.insert((f.time, f.coin.clone())));
    list.sort_by_key(|x| std::cmp::Reverse(x.time));
    Ok(list)
}

pub async fn ledger(hl: &Hyperliquid, user: &str, start: i64, end: i64) -> Result<Vec<LedgerEntry>> {
    let raw = paged(hl, "userNonFundingLedgerUpdates", user, start, end, 5_000).await?;
    let mut list: Vec<LedgerEntry> = raw
        .iter()
        .filter_map(|e| {
            let d = e.get("delta")?;
            let kind = d.get("type")?.as_str()?.to_string();
            let usdc = d.get("usdc").or_else(|| d.get("usdcValue")).or_else(|| d.get("requestedUsd")).and_then(dec);
            let detail = match kind.as_str() {
                "accountClassTransfer" => {
                    if d.get("toPerp").and_then(|b| b.as_bool()).unwrap_or(false) { "Spot → Perp".into() } else { "Perp → Spot".into() }
                }
                "spotTransfer" => format!(
                    "{} {} → {}",
                    d.get("amount").and_then(|x| x.as_str()).unwrap_or(""),
                    d.get("token").and_then(|x| x.as_str()).unwrap_or(""),
                    d.get("destination").and_then(|x| x.as_str()).unwrap_or("")
                ),
                "withdraw" => tr!("Gebühr {}", d.get("fee").and_then(|x| x.as_str()).unwrap_or("0")),
                "vaultDeposit" | "vaultWithdraw" | "vaultCreate" | "vaultDistribution" => {
                    d.get("vault").and_then(|x| x.as_str()).unwrap_or("").to_string()
                }
                "internalTransfer" | "subAccountTransfer" => {
                    d.get("destination").and_then(|x| x.as_str()).unwrap_or("").to_string()
                }
                _ => String::new(),
            };
            Some(LedgerEntry {
                time: e.get("time")?.as_i64()?,
                hash: e.get("hash").and_then(|h| h.as_str()).unwrap_or("").to_string(),
                kind,
                usdc,
                detail,
            })
        })
        .collect();
    let mut seen = std::collections::HashSet::new();
    list.retain(|e| seen.insert((e.time, e.hash.clone(), e.kind.clone(), e.usdc, e.detail.clone())));
    list.sort_by_key(|x| std::cmp::Reverse(x.time));
    Ok(list)
}

pub async fn twap_fills(hl: &Hyperliquid, uni: &UniverseService, user: &str) -> Result<Vec<Fill>> {
    let v = hl.info.post(json!({ "type": "userTwapSliceFills", "user": user }), 40).await?;
    let mut list: Vec<Fill> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| parse::fill(x.get("fill")?, uni))
        .collect();
    list.sort_by_key(|x| std::cmp::Reverse(x.time));
    Ok(list)
}
