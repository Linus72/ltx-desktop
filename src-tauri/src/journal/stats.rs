use crate::tr;
use crate::types::{EquityPoint, HeatCell, JournalStats, JournalTrade, SetupRow};
use chrono::{Datelike, Local, TimeZone, Timelike};
use rust_decimal::Decimal;
use std::collections::BTreeMap;

fn mean(xs: &[Decimal]) -> Option<Decimal> {
    (!xs.is_empty()).then(|| (xs.iter().sum::<Decimal>() / Decimal::from(xs.len())).round_dp(3))
}

fn local(ms: i64) -> chrono::DateTime<Local> {
    Local.timestamp_millis_opt(ms).single().unwrap_or_else(Local::now)
}

pub fn closed_in(trades: &[JournalTrade], from: i64, to: i64) -> Vec<&JournalTrade> {
    let mut v: Vec<&JournalTrade> =
        trades.iter().filter(|t| !t.open && t.closed_at.map(|c| c >= from && c <= to).unwrap_or(false)).collect();
    v.sort_by_key(|t| t.closed_at);
    v
}

pub fn compute(trades: &[JournalTrade], range: &str, from: i64, to: i64) -> JournalStats {
    let list = closed_in(trades, from, to);
    let pnl = |t: &JournalTrade| t.pnl_usd.unwrap_or_default();
    let wins = list.iter().filter(|t| pnl(t) > Decimal::ZERO).count() as u32;
    let losses = list.iter().filter(|t| pnl(t) < Decimal::ZERO).count() as u32;
    let count = list.len() as u32;
    let rs: Vec<Decimal> = list.iter().filter_map(|t| t.r).collect();
    let win_r: Vec<Decimal> = rs.iter().copied().filter(|r| *r > Decimal::ZERO).collect();
    let loss_r: Vec<Decimal> = rs.iter().copied().filter(|r| *r < Decimal::ZERO).collect();

    let mut equity = Vec::new();
    let (mut cum, mut peak, mut dd) = (Decimal::ZERO, Decimal::ZERO, Decimal::ZERO);
    for t in list.iter().filter(|t| t.r.is_some()) {
        cum += t.r.unwrap_or_default();
        peak = peak.max(cum);
        dd = dd.max(peak - cum);
        equity.push(EquityPoint { time: t.closed_at.unwrap_or_default(), r: cum.round_dp(3) });
    }

    let mut cells: BTreeMap<(u8, u8), (u32, Vec<Decimal>)> = BTreeMap::new();
    for t in &list {
        let d = local(t.opened_at);
        let e = cells.entry((d.weekday().number_from_monday() as u8, (d.hour() / 2) as u8)).or_default();
        e.0 += 1;
        if let Some(r) = t.r {
            e.1.push(r);
        }
    }
    let mut heat = Vec::with_capacity(84);
    for wd in 1..=7u8 {
        for block in 0..12u8 {
            let (count, rs) = cells.get(&(wd, block)).cloned().unwrap_or_default();
            heat.push(HeatCell { weekday: wd, block, count, exp_r: mean(&rs) });
        }
    }

    let mut groups: BTreeMap<String, Vec<&JournalTrade>> = BTreeMap::new();
    for t in &list {
        groups.entry(t.setup.clone().unwrap_or_else(|| "Ohne Tag".into())).or_default().push(t);
    }
    let mut setups: Vec<SetupRow> = groups
        .into_iter()
        .map(|(setup, ts)| {
            let n = ts.len() as u32;
            let w = ts.iter().filter(|t| pnl(t) > Decimal::ZERO).count();
            let rs: Vec<Decimal> = ts.iter().filter_map(|t| t.r).collect();
            SetupRow {
                setup,
                count: n,
                win_rate: if n == 0 { Decimal::ZERO } else { (Decimal::from(w) / Decimal::from(n)).round_dp(4) },
                exp_r: mean(&rs),
                total_r: rs.iter().sum::<Decimal>().round_dp(3),
                total_usd: ts.iter().map(|t| pnl(t)).sum::<Decimal>().round_dp(2),
            }
        })
        .collect();
    setups.sort_by_key(|r| std::cmp::Reverse(r.count));

    JournalStats {
        range: range.into(),
        from,
        to,
        count,
        with_r: rs.len() as u32,
        wins,
        losses,
        win_rate: if count == 0 { Decimal::ZERO } else { (Decimal::from(wins) / Decimal::from(count)).round_dp(4) },
        avg_win_r: mean(&win_r),
        avg_loss_r: mean(&loss_r),
        expectancy_r: mean(&rs),
        total_r: rs.iter().sum::<Decimal>().round_dp(3),
        total_usd: list.iter().map(|t| pnl(t)).sum::<Decimal>().round_dp(2),
        max_dd_r: dd.round_dp(3),
        equity,
        heat,
        setups,
    }
}

fn opt(d: Option<Decimal>) -> String {
    d.map(|x| x.normalize().to_string()).unwrap_or_default()
}

fn when(ms: i64) -> String {
    local(ms).format("%Y-%m-%d %H:%M").to_string()
}

fn duration(t: &JournalTrade) -> String {
    let Some(c) = t.closed_at else { return tr!("offen") };
    let m = (c - t.opened_at) / 60_000;
    if m >= 60 {
        format!("{}h {}m", m / 60, m % 60)
    } else {
        format!("{m}m")
    }
}

fn reason_text(r: Option<&str>) -> String {
    match r {
        Some("Ziel") => tr!("Ziel"),
        Some("Manuell") => tr!("Manuell"),
        Some(x) => x.to_string(),
        None => String::new(),
    }
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', ';']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn to_csv(trades: &[&JournalTrade]) -> String {
    let mut out = tr!(
        "id,markt,seite,groesse,einstieg,ausstieg,stop,ziel,risiko_usd,ergebnis_usd,r,gebuehren,funding,eroeffnet,geschlossen,dauer,mae_usd,mfe_usd,ausstiegsgrund,setup,tilt,notiz\n"
    );
    for t in trades {
        let row = [
            t.id.to_string(),
            t.coin.clone(),
            if t.is_long { "Long" } else { "Short" }.into(),
            t.size.normalize().to_string(),
            t.entry_px.normalize().to_string(),
            opt(t.exit_px.map(|x| x.round_dp(8))),
            opt(t.stop_px),
            opt(t.target_px),
            opt(t.risk_usd.map(|x| x.round_dp(2))),
            opt(t.pnl_usd.map(|x| x.round_dp(2))),
            opt(t.r.map(|x| x.round_dp(2))),
            t.fees.round_dp(4).normalize().to_string(),
            t.funding.round_dp(4).normalize().to_string(),
            when(t.opened_at),
            t.closed_at.map(when).unwrap_or_default(),
            duration(t),
            t.mae_usd.normalize().to_string(),
            t.mfe_usd.normalize().to_string(),
            reason_text(t.exit_reason.as_deref()),
            t.setup.clone().unwrap_or_default(),
            t.tilt.join(" | "),
            t.note.clone(),
        ];
        out.push_str(&row.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    out
}

fn pct(d: Decimal) -> String {
    format!("{} %", (d * Decimal::ONE_HUNDRED).round_dp(1))
}

fn r_str(d: Option<Decimal>) -> String {
    d.map(|x| format!("{} R", x.round_dp(2))).unwrap_or_else(|| "–".into())
}

pub fn to_markdown(title: &str, s: &JournalStats, trades: &[&JournalTrade]) -> String {
    let mut md = format!(
        "# {title}\n\n{}\n\n",
        tr!("Zeitraum: {} bis {}, Datenbasis: {} Trades ({} mit R)", when(s.from.max(0)), when(s.to), s.count, s.with_r)
    );
    md.push_str(&tr!("| Kennzahl | Wert |\n|---|---|\n"));
    md.push_str(&tr!("| Trades | {} |\n| Trefferquote | {} |\n", s.count, pct(s.win_rate)));
    md.push_str(&tr!("| Ø Gewinn | {} |\n| Ø Verlust | {} |\n", r_str(s.avg_win_r), r_str(s.avg_loss_r)));
    md.push_str(&tr!("| Erwartungswert | {} |\n| Summe | {} R / {} USD |\n", r_str(s.expectancy_r), s.total_r.round_dp(2), s.total_usd));
    md.push_str(&tr!("| Max. Drawdown | {} R |\n\n", s.max_dd_r.round_dp(2)));
    if !s.setups.is_empty() {
        md.push_str(&tr!("## Nach Setup\n\n| Setup | Trades | Treffer | Erwartungswert | Summe R |\n|---|---|---|---|---|\n"));
        for r in &s.setups {
            let setup = if r.setup == "Ohne Tag" { tr!("Ohne Tag") } else { r.setup.clone() };
            md.push_str(&format!("| {} | {} | {} | {} | {} |\n", setup, r.count, pct(r.win_rate), r_str(r.exp_r), r.total_r.round_dp(2)));
        }
        md.push('\n');
    }
    md.push_str(&tr!("## Trades\n\n| Zeit | Markt | Seite | Ergebnis | R | Grund | Setup | Notiz |\n|---|---|---|---|---|---|---|---|\n"));
    for t in trades {
        md.push_str(&format!(
            "| {} | {} | {} | {} USD | {} | {} | {} | {} |\n",
            when(t.opened_at),
            t.coin,
            if t.is_long { "Long" } else { "Short" },
            t.pnl_usd.map(|p| p.round_dp(2).to_string()).unwrap_or_else(|| tr!("offen")),
            r_str(t.r),
            reason_text(t.exit_reason.as_deref()),
            t.setup.clone().unwrap_or_default(),
            t.note.replace('|', "/").replace('\n', " "),
        ));
    }
    md
}

pub fn session_report(day: &str, s: &JournalStats, trades: &[&JournalTrade], notes: &[String]) -> String {
    let mut md = to_markdown(&tr!("Sitzungsbericht {}", day), s, trades);
    let tilts: Vec<String> = trades.iter().flat_map(|t| t.tilt.iter().map(move |x| format!("{}: {x}", t.coin))).collect();
    if !tilts.is_empty() || !notes.is_empty() {
        md.push_str(&tr!("\n## Hinweise\n\n"));
        for n in notes.iter().chain(tilts.iter()) {
            md.push_str(&format!("- {n}\n"));
        }
    }
    md
}
