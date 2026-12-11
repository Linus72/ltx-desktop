use super::Telegram;
use crate::market::universe::now_ms;
use crate::state::AppState;
use crate::trading::exec::{self, Env};
use rust_decimal::Decimal;
use std::sync::Arc;
use tauri::Manager;

pub const HELP: &str = "LTX-Fernbedienung\n/status – Konto, Ergebnis, Sperren\n/positionen – offene Positionen\n/orders – offene Orders\n/flat – alle Positionen reduce-only schließen (Bestätigung mit /flat ok)\n/cancel – alle Orders löschen, der letzte Stop einer Position bleibt bei Stop-Pflicht stehen\n/sperren – Handel bis Ende des Handelstags sperren\n/hilfe – diese Liste\nPositionen eröffnen, Limits ändern oder Sperren aufheben geht nur in der App.";

const FLAT_WINDOW_MS: i64 = 60_000;
const MAX_ORDERS: usize = 30;

pub(crate) fn flat_confirmed(asked: Option<i64>, now: i64) -> bool {
    asked.map(|t| (0..=FLAT_WINDOW_MS).contains(&(now - t))).unwrap_or(false)
}

pub fn word(text: &str) -> String {
    text.split_whitespace().next().unwrap_or("").split('@').next().unwrap_or("").to_lowercase()
}

fn n(d: Decimal) -> String {
    d.normalize().to_string()
}

fn usd(d: Decimal) -> String {
    let r = d.round_dp(2);
    if r >= Decimal::ZERO {
        format!("{r} $")
    } else {
        format!("−{} $", -r)
    }
}

fn signed(d: Decimal) -> String {
    if d > Decimal::ZERO {
        format!("+{}", usd(d))
    } else {
        usd(d)
    }
}

pub async fn handle(tg: &Arc<Telegram>, text: &str) -> String {
    let Some(app) = tg.app() else { return "LTX startet noch.".into() };
    let st = app.state::<AppState>();
    let lower = text.trim().to_lowercase();
    match word(text).as_str() {
        "/hilfe" | "/help" | "/start" => HELP.into(),
        "/status" => status(&st),
        "/positionen" => positions(&st),
        "/orders" => orders(&st),
        "/flat" if lower.split_whitespace().nth(1) == Some("ok") => flat_confirm(tg, &st).await,
        "/flat" => flat_ask(tg, &st),
        "/cancel" => cancel(&st).await,
        "/sperren" => lock(&st),
        _ => "Unbekannter Befehl. /hilfe zeigt alle Befehle.".into(),
    }
}

fn account_line(st: &AppState) -> Option<(String, String)> {
    let a = st.accounts.active()?;
    let short = format!("{}…{}", &a.user[..6.min(a.user.len())], &a.user[a.user.len().saturating_sub(4)..]);
    Some((a.user.clone(), format!("{} ({short})", a.account.label)))
}

fn status(st: &AppState) -> String {
    let core = st.core();
    let Some((user, label)) = account_line(st) else { return format!("LTX · {} · kein Konto aktiv", core.net.as_str()) };
    let snap = st.accounts.snapshot.read().clone();
    let sm = &snap.summary;
    let conn = core.hl.ws.state().borrow().clone();
    let mut out = vec![
        format!("LTX · {} · {label}", core.net.as_str()),
        format!(
            "Kontowert {} · uPnL {} · Margin {}",
            usd(sm.total_value),
            signed(sm.unrealized_pnl),
            sm.margin_usage_pct.map(|p| format!("{} %", p.round_dp(1))).unwrap_or_else(|| "–".into())
        ),
        format!(
            "Positionen {} · Orders {} · Algos {}",
            snap.positions.len(),
            snap.open_orders.len(),
            crate::algo::get().map(|a| a.running()).unwrap_or(0)
        ),
        format!(
            "Verbindung: {}{}",
            match conn.status {
                crate::types::ConnStatus::Connected => "verbunden",
                crate::types::ConnStatus::Connecting => "verbindet",
                crate::types::ConnStatus::Disconnected => "getrennt",
            },
            if conn.stale { " (Daten veraltet)" } else { "" }
        ),
    ];
    if let Some(g) = crate::trading::guard::engine() {
        let rs = g.status(core.net, Some(&user), &snap);
        let r = rs.realized_r.map(|r| format!(" ({r} R)")).unwrap_or_default();
        out.push(format!("Heute: realisiert {}{r} · offenes Risiko {} · Trades {}", signed(rs.realized_usd), usd(rs.open_risk_usd), rs.trades_today));
        match rs.lock {
            Some(l) => out.push(format!("Gesperrt bis {}: {}", crate::trading::rules::clock(l.until), l.reason)),
            None => out.push("Keine Sperre aktiv".into()),
        }
    }
    out.join("\n")
}

fn positions(st: &AppState) -> String {
    let snap = st.accounts.snapshot.read().clone();
    if snap.positions.is_empty() {
        return "Keine offenen Positionen.".into();
    }
    let core = st.core();
    snap.positions
        .iter()
        .map(|p| {
            let name = core.universe.market(&p.market_id).map(|m| m.display).unwrap_or_else(|| p.coin.clone());
            let mut parts = vec![format!(
                "{name} {} {} @ {}",
                if p.is_long { "Long" } else { "Short" },
                n(p.size),
                p.entry_px.map(n).unwrap_or_else(|| "–".into())
            )];
            if let Some(m) = p.mark_px {
                parts.push(format!("Mark {}", n(m)));
            }
            parts.push(format!("uPnL {} ({} %)", signed(p.unrealized_pnl), p.roe_pct.round_dp(1)));
            if let Some(sl) = p.sl {
                parts.push(format!("Stop {}", n(sl)));
            }
            if let Some(l) = p.liq_px {
                parts.push(format!("Liq {}", n(l)));
            }
            parts.join(" · ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn orders(st: &AppState) -> String {
    let snap = st.accounts.snapshot.read().clone();
    if snap.open_orders.is_empty() {
        return "Keine offenen Orders.".into();
    }
    let core = st.core();
    let mut lines: Vec<String> = snap
        .open_orders
        .iter()
        .take(MAX_ORDERS)
        .map(|o| {
            let name = core.universe.market(&o.market_id).map(|m| m.display).unwrap_or_else(|| o.coin.clone());
            let px = match o.trigger_px {
                Some(t) if o.is_trigger => format!("Auslöser {}", n(t)),
                _ => format!("@ {}", n(o.limit_px)),
            };
            format!("{name} {} {} {} {px}{}", if o.is_buy { "Kauf" } else { "Verkauf" }, o.order_type, n(o.sz), if o.reduce_only { " · reduce-only" } else { "" })
        })
        .collect();
    if snap.open_orders.len() > MAX_ORDERS {
        lines.push(format!("… und {} weitere", snap.open_orders.len() - MAX_ORDERS));
    }
    lines.join("\n")
}

fn flat_ask(tg: &Arc<Telegram>, st: &AppState) -> String {
    let count = st.accounts.snapshot.read().positions.len();
    if count == 0 {
        return "Keine offenen Positionen.".into();
    }
    if st.accounts.active().map(|a| !a.can_trade).unwrap_or(true) {
        return "Das aktive Konto kann nicht handeln.".into();
    }
    *tg.flat_pending.lock() = Some(now_ms());
    format!("{count} Position(en) reduce-only schließen und laufende Algos pausieren? Zur Bestätigung innerhalb von 60 s /flat ok senden.")
}

async fn flat_confirm(tg: &Arc<Telegram>, st: &AppState) -> String {
    let asked = tg.flat_pending.lock().take();
    if !flat_confirmed(asked, now_ms()) {
        return "Keine offene Anfrage. Erst /flat senden, dann innerhalb von 60 s /flat ok.".into();
    }
    let mut out = Vec::new();
    if let Some(algo) = crate::algo::get() {
        let ids: Vec<i64> = algo.state(st).algos.iter().filter(|a| a.status.open()).map(|a| a.id).collect();
        for id in ids {
            if let Err(e) = algo.pause(st, id).await {
                out.push(format!("Algo {id}: {e}"));
            }
        }
    }
    let core = st.core();
    let settings = st.settings();
    let positions = st.accounts.snapshot.read().positions.clone();
    for p in positions {
        let book = crate::pro::protect::book(st, &p.market_id);
        let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: book.as_ref() };
        let name = core.universe.market(&p.market_id).map(|m| m.display).unwrap_or_else(|| p.coin.clone());
        match exec::close_position(&env, &p.market_id, Decimal::ONE_HUNDRED, None).await {
            Ok(r) if r.ok => out.push(format!("{name}: geschlossen")),
            Ok(r) => out.push(format!("{name}: {}", r.message)),
            Err(e) => out.push(format!("{name}: {e}")),
        }
    }
    if out.is_empty() {
        "Keine offenen Positionen.".into()
    } else {
        out.join("\n")
    }
}

async fn cancel(st: &AppState) -> String {
    let oids: Vec<u64> = st.accounts.snapshot.read().open_orders.iter().map(|o| o.oid).collect();
    if oids.is_empty() {
        return "Keine offenen Orders.".into();
    }
    let core = st.core();
    let settings = st.settings();
    let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: None };
    match exec::cancel_checked(&env, &oids).await {
        Ok(r) if r.ok => format!("{} Order(s) gelöscht.", oids.len()),
        Ok(r) => r.message,
        Err(e) => e.to_string(),
    }
}

fn lock(st: &AppState) -> String {
    let Some((user, _)) = account_line(st) else { return "Kein Konto aktiv.".into() };
    let Some(g) = crate::trading::guard::engine() else { return "Risiko-Engine nicht bereit.".into() };
    let until = g.lock_until_day_end(st.core().net, &user, "Per Telegram gesperrt");
    format!("Handel gesperrt bis {}. Reduzieren bleibt erlaubt. Aufheben geht nur in der App.", crate::trading::rules::clock(until))
}
