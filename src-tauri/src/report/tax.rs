use crate::account::history;
use crate::error::{AppError, Result};
use crate::hl::Hyperliquid;
use crate::market::universe::UniverseService;
use crate::network::Network;
use crate::types::TaxExport;
use chrono::{SecondsFormat, TimeZone, Utc};
use std::path::Path;

const HEADER: [&str; 15] = [
    "zeit_utc",
    "typ",
    "markt",
    "coin",
    "seite",
    "menge",
    "preis",
    "wert_usd",
    "gebuehr",
    "gebuehr_token",
    "realisierter_pnl",
    "funding_usd",
    "betrag_usdc",
    "detail",
    "hash",
];

fn iso(ms: i64) -> String {
    Utc.timestamp_millis_opt(ms).single().map(|t| t.to_rfc3339_opts(SecondsFormat::Millis, true)).unwrap_or_default()
}

fn day(ms: i64) -> String {
    Utc.timestamp_millis_opt(ms).single().map(|t| t.format("%Y%m%d").to_string()).unwrap_or_default()
}

fn esc(c: &str) -> String {
    if c.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", c.replace('"', "\"\""))
    } else {
        c.to_string()
    }
}

fn ledger_kind(k: &str) -> String {
    match k {
        "deposit" => "Einzahlung".into(),
        "withdraw" => "Auszahlung".into(),
        other => other.to_string(),
    }
}

const FILLS_REACHABLE: usize = 10_000;

pub async fn export(hl: &Hyperliquid, uni: &UniverseService, net: Network, user: &str, from: i64, to: i64, dir: &Path) -> Result<TaxExport> {
    if to <= from {
        return Err(AppError::Invalid("Zeitraum leer".into()));
    }
    let until = to.max(crate::market::universe::now_ms());
    let (reachable, fundings, ledger) =
        tokio::try_join!(history::fills(hl, uni, user, from, until), history::funding(hl, user, from, to), history::ledger(hl, user, from, to))?;
    let mut notes = Vec::new();
    if reachable.len() >= FILLS_REACHABLE - 100 {
        notes.push("Hyperliquid liefert nur die letzten 10 000 Fills. Ältere Fills in diesem Zeitraum können fehlen.".into());
    }
    let fills: Vec<_> = reachable.into_iter().filter(|f| f.time >= from && f.time <= to).collect();
    if fundings.len() >= 10_000 {
        notes.push("Über 10 000 Funding-Zahlungen: Zeitraum verkleinern.".into());
    }
    if ledger.len() >= 5_000 {
        notes.push("Über 5 000 Ein- und Auszahlungen: Zeitraum verkleinern.".into());
    }
    let mut rows: Vec<(i64, [String; 15])> = Vec::new();
    for f in &fills {
        let markt = f.market_id.as_deref().and_then(|id| uni.market(id)).map(|m| m.display).unwrap_or_else(|| f.coin.clone());
        rows.push((
            f.time,
            [
                iso(f.time),
                "Fill".into(),
                markt,
                f.coin.clone(),
                if f.is_buy { "Kauf" } else { "Verkauf" }.into(),
                f.sz.to_string(),
                f.px.to_string(),
                f.notional.to_string(),
                f.fee.to_string(),
                f.fee_token.clone(),
                f.closed_pnl.to_string(),
                String::new(),
                String::new(),
                f.dir.clone(),
                f.hash.clone(),
            ],
        ));
    }
    for p in &fundings {
        let markt = uni.market_by_coin(&p.coin).map(|m| m.display).unwrap_or_else(|| p.coin.clone());
        rows.push((
            p.time,
            [
                iso(p.time),
                "Funding".into(),
                markt,
                p.coin.clone(),
                String::new(),
                p.szi.to_string(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                p.usdc.to_string(),
                String::new(),
                format!("Rate {}", p.rate),
                String::new(),
            ],
        ));
    }
    for e in &ledger {
        rows.push((
            e.time,
            [
                iso(e.time),
                ledger_kind(&e.kind),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                e.usdc.map(|u| u.to_string()).unwrap_or_default(),
                e.detail.clone(),
                e.hash.clone(),
            ],
        ));
    }
    rows.sort_by_key(|r| r.0);
    let mut body = HEADER.join(",") + "\n";
    for (_, r) in &rows {
        body += &r.iter().map(|c| esc(c)).collect::<Vec<_>>().join(",");
        body.push('\n');
    }
    std::fs::create_dir_all(dir).map_err(|e| AppError::Other(format!("Ordner {} nicht anlegbar: {e}", dir.display())))?;
    let short: String = user.trim_start_matches("0x").chars().take(8).collect();
    let stem = format!("ltx_steuer_{}_{}_{}_{}", net.as_str(), short, day(from), day(to - 1));
    let mut path = dir.join(format!("{stem}.csv"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stem}-{n}.csv"));
        n += 1;
    }
    std::fs::write(&path, body).map_err(|e| AppError::Other(format!("CSV nicht geschrieben: {e}")))?;
    Ok(TaxExport { path: path.display().to_string(), fills: fills.len() as u32, fundings: fundings.len() as u32, transfers: ledger.len() as u32, notes })
}
