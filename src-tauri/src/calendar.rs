use crate::db::Db;
use crate::error::{AppError, Result};
use crate::market::universe::now_ms;
use crate::types::{CalendarEvent, EventKind, ImportResult};
use jiff::civil::{Date, DateTime, Time};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use rusqlite::params;

pub struct Known {
    pub id: String,
    pub coin: String,
    pub display: String,
}

fn kind_str(k: EventKind) -> &'static str {
    match k {
        EventKind::Earnings => "earnings",
        EventKind::Cpi => "cpi",
        EventKind::Fomc => "fomc",
        EventKind::Other => "other",
    }
}

fn kind_from(s: &str) -> Option<EventKind> {
    let l = s.trim().to_lowercase();
    if l.contains("quartal") || l.contains("earning") {
        Some(EventKind::Earnings)
    } else if l.contains("cpi") || l.contains("verbraucherpreis") {
        Some(EventKind::Cpi)
    } else if l.contains("fomc") || l.contains("fed ") || l == "fed" {
        Some(EventKind::Fomc)
    } else if l.contains("sonstig") || l == "other" {
        Some(EventKind::Other)
    } else {
        None
    }
}

fn read(r: &rusqlite::Row) -> rusqlite::Result<CalendarEvent> {
    let kind: String = r.get(3)?;
    let markets: String = r.get(4)?;
    Ok(CalendarEvent {
        id: r.get(0)?,
        time: r.get(1)?,
        title: r.get(2)?,
        kind: match kind.as_str() {
            "earnings" => EventKind::Earnings,
            "cpi" => EventKind::Cpi,
            "fomc" => EventKind::Fomc,
            _ => EventKind::Other,
        },
        markets: serde_json::from_str(&markets).unwrap_or_default(),
    })
}

pub fn list(db: &Db) -> Vec<CalendarEvent> {
    db.with(|c| {
        let mut st = c.prepare("SELECT id, time, title, kind, markets FROM calendar ORDER BY time")?;
        let rows = st.query_map([], read)?.filter_map(|r| r.ok()).collect::<Vec<_>>();
        Ok(rows)
    })
    .unwrap_or_default()
}

fn exists(db: &Db, time: i64, title: &str) -> bool {
    db.with(|c| c.query_row("SELECT COUNT(*) FROM calendar WHERE time = ?1 AND title = ?2", params![time, title], |r| r.get::<_, i64>(0)))
        .map(|n| n > 0)
        .unwrap_or(false)
}

pub fn add(db: &Db, e: &CalendarEvent) -> Result<bool> {
    let title = e.title.trim();
    if title.is_empty() {
        return Err(AppError::Invalid(crate::tr!("Titel fehlt")));
    }
    if e.time <= 0 {
        return Err(AppError::Invalid(crate::tr!("Zeit fehlt")));
    }
    if exists(db, e.time, title) {
        return Ok(false);
    }
    let markets = serde_json::to_string(&e.markets)?;
    db.with(|c| {
        c.execute(
            "INSERT INTO calendar (time, title, kind, markets, created) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![e.time, title, kind_str(e.kind), markets, now_ms()],
        )?;
        Ok(())
    })?;
    Ok(true)
}

pub fn delete(db: &Db, id: i64) -> Result<()> {
    db.with(|c| {
        c.execute("DELETE FROM calendar WHERE id = ?1", params![id])?;
        Ok(())
    })
}

pub fn affects(e: &CalendarEvent, market_id: &str, coin: &str) -> bool {
    e.markets.is_empty() || e.markets.iter().any(|m| m == market_id || m.eq_ignore_ascii_case(coin))
}

pub fn hit(db: &Db, before_min: u32, after_min: u32, market_id: &str, coin: &str, now: i64) -> Option<CalendarEvent> {
    let lo = now - i64::from(after_min) * 60_000;
    let hi = now + i64::from(before_min) * 60_000;
    db.with(|c| {
        let mut st = c.prepare("SELECT id, time, title, kind, markets FROM calendar WHERE time BETWEEN ?1 AND ?2 ORDER BY time")?;
        let rows = st.query_map(params![lo, hi], read)?.filter_map(|r| r.ok()).collect::<Vec<_>>();
        Ok(rows)
    })
    .ok()?
    .into_iter()
    .find(|e| affects(e, market_id, coin))
}

fn resolve(token: &str, known: &[Known]) -> Option<Option<String>> {
    let t = token.trim();
    if t.is_empty() {
        return None;
    }
    if ["alle", "all", "*"].contains(&t.to_lowercase().as_str()) {
        return Some(None);
    }
    let m = known
        .iter()
        .find(|k| k.id == t || k.coin.eq_ignore_ascii_case(t) || k.display.eq_ignore_ascii_case(t))
        .map(|k| k.id.clone())
        .unwrap_or_else(|| t.to_string());
    Some(Some(m))
}

fn markets_from(list: &str, known: &[Known]) -> Vec<String> {
    let mut out = Vec::new();
    for tok in list.split(',') {
        match resolve(tok, known) {
            Some(None) => return vec![],
            Some(Some(m)) => out.push(m),
            None => {}
        }
    }
    out
}

fn utc(d: Date, t: Time) -> Option<i64> {
    Some(DateTime::from_parts(d, t).to_zoned_datetime(TimeZone::UTC).ok()?.timestamp().as_millisecond())
}

fn ics_time(params: &str, value: &str) -> Option<i64> {
    let v = value.trim();
    let date = Date::new(v.get(0..4)?.parse().ok()?, v.get(4..6)?.parse().ok()?, v.get(6..8)?.parse().ok()?).ok()?;
    if v.len() < 15 || params.contains("VALUE=DATE") && !v.contains('T') {
        return utc(date, Time::midnight());
    }
    let time = Time::new(v.get(9..11)?.parse().ok()?, v.get(11..13)?.parse().ok()?, v.get(13..15)?.parse().ok()?, 0).ok()?;
    if v.ends_with('Z') {
        return utc(date, time);
    }
    let tz = match params.split(';').find_map(|p| p.strip_prefix("TZID=")) {
        Some(n) => TimeZone::get(n.trim_matches('"')).ok()?,
        None => TimeZone::UTC,
    };
    Some(DateTime::from_parts(date, time).to_zoned_datetime(tz).ok()?.timestamp().as_millisecond())
}

fn unescape(s: &str) -> String {
    s.replace(r"\n", " ").replace(r"\,", ",").replace(r"\;", ";").replace(r"\\", r"\")
}

pub fn import_ics(db: &Db, text: &str, known: &[Known]) -> ImportResult {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.lines() {
        let l = raw.trim_end_matches('\r');
        if (l.starts_with(' ') || l.starts_with('\t')) && !lines.is_empty() {
            if let Some(last) = lines.last_mut() {
                last.push_str(&l[1..]);
            }
        } else {
            lines.push(l.to_string());
        }
    }
    let mut res = ImportResult::default();
    let mut cur: Option<(Option<i64>, String, Vec<String>)> = None;
    let mut nested = 0usize;
    for l in &lines {
        if l == "BEGIN:VEVENT" {
            cur = Some((None, String::new(), Vec::new()));
            nested = 0;
            continue;
        }
        if cur.is_some() && l != "END:VEVENT" {
            if l.starts_with("BEGIN:") {
                nested += 1;
                continue;
            }
            if l.starts_with("END:") {
                nested = nested.saturating_sub(1);
                continue;
            }
            if nested > 0 {
                continue;
            }
        }
        if l == "END:VEVENT" {
            if let Some((time, title, cats)) = cur.take() {
                let Some(time) = time else {
                    res.errors.push(crate::tr!("{}: DTSTART fehlt, ist ungültig oder nennt eine unbekannte Zeitzone", if title.is_empty() { crate::i18n::text("Termin") } else { &title }));
                    continue;
                };
                if title.is_empty() {
                    res.errors.push(crate::tr!("Termin ohne SUMMARY"));
                    continue;
                }
                let kind = cats.iter().find_map(|c| kind_from(c)).or_else(|| kind_from(&title)).unwrap_or(EventKind::Other);
                let markets: Vec<String> = cats.iter().filter(|c| kind_from(c).is_none()).filter_map(|c| resolve(c, known)).flatten().collect();
                tally(&mut res, add(db, &CalendarEvent { id: 0, time, title, kind, markets }));
            }
            continue;
        }
        let Some(ev) = cur.as_mut() else { continue };
        let Some((head, value)) = l.split_once(':') else { continue };
        let (name, params) = head.split_once(';').unwrap_or((head, ""));
        match name.to_uppercase().as_str() {
            "DTSTART" => ev.0 = ics_time(params, value),
            "SUMMARY" => ev.1 = unescape(value).trim().to_string(),
            "CATEGORIES" => ev.2.extend(value.split(',').map(|c| unescape(c).trim().to_string()).filter(|c| !c.is_empty())),
            _ => {}
        }
    }
    res
}

fn tally(res: &mut ImportResult, r: Result<bool>) {
    match r {
        Ok(true) => res.added += 1,
        Ok(false) => res.skipped += 1,
        Err(e) => res.errors.push(e.to_string()),
    }
}

fn csv_time(s: &str) -> Option<i64> {
    let s = s.trim();
    if let Ok(t) = s.parse::<Timestamp>() {
        return Some(t.as_millisecond());
    }
    if let Ok(dt) = s.replacen(' ', "T", 1).parse::<DateTime>() {
        return Some(dt.to_zoned_datetime(TimeZone::UTC).ok()?.timestamp().as_millisecond());
    }
    s.parse::<Date>().ok().and_then(|d| utc(d, Time::midnight()))
}

pub fn import_csv(db: &Db, text: &str, known: &[Known]) -> ImportResult {
    let mut res = ImportResult::default();
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim().trim_start_matches('\u{feff}');
        if l.is_empty() {
            continue;
        }
        let cols: Vec<&str> = l.split(';').collect();
        if i == 0 && cols.first().is_some_and(|c| c.trim().eq_ignore_ascii_case("zeit") || c.trim().eq_ignore_ascii_case("time")) {
            continue;
        }
        if cols.len() < 2 {
            res.errors.push(crate::tr!("Zeile {}: zu wenige Spalten", i + 1));
            continue;
        }
        let Some(time) = csv_time(cols[0]) else {
            res.errors.push(crate::tr!("Zeile {}: Zeit {} ungültig", i + 1, cols[0].trim()));
            continue;
        };
        let kind = cols.get(2).and_then(|k| kind_from(k)).unwrap_or(EventKind::Other);
        let markets = cols.get(3).map(|m| markets_from(m, known)).unwrap_or_default();
        tally(&mut res, add(db, &CalendarEvent { id: 0, time, title: cols[1].trim().to_string(), kind, markets }));
    }
    res
}
