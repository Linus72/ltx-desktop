use crate::error::{AppError, Result};
use crate::types::{ExchangeSession, MarketHours, SessionsFile};
use jiff::civil::{Date, DateTime, Time};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use parking_lot::RwLock;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

static STORE: OnceLock<Arc<Sessions>> = OnceLock::new();

pub fn init(dir: &Path) -> Arc<Sessions> {
    STORE.get_or_init(|| Arc::new(Sessions::open(dir.join("hip3_sessions.json")))).clone()
}

pub fn get() -> Option<Arc<Sessions>> {
    STORE.get().cloned()
}

const GAP_MS: i64 = 36 * 3_600_000;
const LOOKAHEAD_DAYS: usize = 16;

pub struct Sessions {
    path: PathBuf,
    file: RwLock<SessionsFile>,
}

struct Window {
    open: i64,
    close: i64,
}

fn hm(s: &str) -> Option<Time> {
    let (h, m) = s.trim().split_once(':')?;
    Time::new(h.parse().ok()?, m.parse().ok()?, 0, 0).ok()
}

fn at(d: Date, t: Time, tz: &TimeZone) -> Option<i64> {
    Some(DateTime::from_parts(d, t).to_zoned_datetime(tz.clone()).ok()?.timestamp().as_millisecond())
}

fn validate(s: &ExchangeSession) -> std::result::Result<(), String> {
    if s.name.trim().is_empty() {
        return Err(crate::tr!("Sitzung ohne Namen"));
    }
    TimeZone::get(&s.tz).map_err(|e| crate::tr!("{}: Zeitzone {} unbekannt ({})", s.name, s.tz, e))?;
    hm(&s.open).ok_or_else(|| crate::tr!("{}: Öffnung {} ungültig (HH:MM)", s.name, s.open))?;
    hm(&s.close).ok_or_else(|| crate::tr!("{}: Schluss {} ungültig (HH:MM)", s.name, s.close))?;
    if s.days.is_empty() || s.days.iter().any(|d| !(1..=7).contains(d)) {
        return Err(crate::tr!("{}: Wochentage 1 (Mo) bis 7 (So)", s.name));
    }
    for h in &s.holidays {
        h.parse::<Date>().map_err(|_| crate::tr!("{}: Feiertag {} ungültig (JJJJ-MM-TT)", s.name, h))?;
    }
    Ok(())
}

fn windows(s: &ExchangeSession, now: i64) -> std::result::Result<Vec<Window>, String> {
    validate(s)?;
    let tz = TimeZone::get(&s.tz).map_err(|e| e.to_string())?;
    let (open_t, close_t) = (hm(&s.open).unwrap_or_default(), hm(&s.close).unwrap_or_default());
    let holidays: Vec<Date> = s.holidays.iter().filter_map(|h| h.parse().ok()).collect();
    let today = Timestamp::from_millisecond(now).map_err(|e| e.to_string())?.to_zoned_datetime(tz.clone()).date();
    let mut d = today.yesterday().map_err(|e| e.to_string())?.yesterday().map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for _ in 0..LOOKAHEAD_DAYS {
        let wd = d.weekday().to_monday_one_offset() as u8;
        if s.days.contains(&wd) && !holidays.contains(&d) {
            let close_day = if close_t <= open_t { d.tomorrow().map_err(|e| e.to_string())? } else { d };
            if let (Some(open), Some(close)) = (at(d, open_t, &tz), at(close_day, close_t, &tz)) {
                out.push(Window { open, close });
            }
        }
        d = d.tomorrow().map_err(|e| e.to_string())?;
    }
    Ok(out)
}

pub fn hours_of(s: &ExchangeSession, market_id: &str, now: i64) -> MarketHours {
    let mut h = MarketHours { market_id: market_id.into(), session: Some(s.name.clone()), ..Default::default() };
    let w = match windows(s, now) {
        Ok(w) => w,
        Err(e) => {
            h.error = Some(e);
            return h;
        }
    };
    let cur = w.iter().find(|x| x.open <= now && now < x.close);
    h.open = Some(cur.is_some());
    h.next_close = cur.map(|c| c.close);
    h.next_open = w.iter().find(|x| x.open > now).map(|x| x.open);
    let from = match cur {
        Some(c) => Some(c.close),
        None => w.iter().filter(|x| x.close <= now).map(|x| x.close).max(),
    };
    let until = from.and_then(|f| w.iter().find(|x| x.open >= f).map(|x| x.open));
    if let (Some(f), Some(u)) = (from, until) {
        h.weekend_gap = u - f > GAP_MS;
        h.gap_from = Some(f);
        h.gap_until = Some(u);
    }
    h
}

impl Sessions {
    fn open(path: PathBuf) -> Self {
        if !path.exists() {
            let empty = serde_json::to_string_pretty(&SessionsFile::default()).unwrap_or_else(|_| "{}".into());
            if let Err(e) = std::fs::write(&path, empty) {
                tracing::warn!(%e, "hip3_sessions.json nicht angelegt");
            }
        }
        let me = Self { path, file: RwLock::new(SessionsFile::default()) };
        me.reload();
        me
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn reload(&self) -> SessionsFile {
        match std::fs::read_to_string(&self.path).map(|t| serde_json::from_str::<SessionsFile>(&t)) {
            Ok(Ok(f)) => *self.file.write() = f,
            Ok(Err(e)) => tracing::warn!(%e, "hip3_sessions.json nicht lesbar, Datei bleibt unverändert"),
            Err(e) => tracing::warn!(%e, "hip3_sessions.json fehlt"),
        }
        self.file.read().clone()
    }

    pub fn file(&self) -> SessionsFile {
        self.file.read().clone()
    }

    pub fn save(&self, mut f: SessionsFile) -> Result<SessionsFile> {
        for s in f.sessions.iter_mut() {
            s.name = s.name.trim().to_string();
            s.days.sort_unstable();
            s.days.dedup();
            validate(s).map_err(AppError::Invalid)?;
        }
        let mut names: Vec<&str> = f.sessions.iter().map(|s| s.name.as_str()).collect();
        names.sort_unstable();
        if names.windows(2).any(|w| w[0] == w[1]) {
            return Err(AppError::Invalid(crate::tr!("Sitzungsnamen müssen eindeutig sein")));
        }
        f.markets.retain(|_, v| !v.is_empty());
        if let Some((m, s)) = f.markets.iter().find(|(_, s)| !names.contains(&s.as_str())) {
            return Err(AppError::Invalid(crate::tr!("{}: Sitzung {} gibt es nicht", m, s)));
        }
        let text = serde_json::to_string_pretty(&f)?;
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, text).map_err(|e| AppError::Other(e.to_string()))?;
        std::fs::rename(&tmp, &self.path).map_err(|e| AppError::Other(e.to_string()))?;
        *self.file.write() = f.clone();
        Ok(f)
    }

    pub fn hours(&self, market_id: &str, now: i64) -> Option<MarketHours> {
        let f = self.file.read();
        let name = f.markets.get(market_id)?;
        Some(match f.sessions.iter().find(|s| &s.name == name) {
            Some(s) => hours_of(s, market_id, now),
            None => MarketHours { market_id: market_id.into(), session: Some(name.clone()), error: Some(crate::tr!("Sitzung fehlt")), ..Default::default() },
        })
    }

    pub fn mapped(&self) -> Vec<String> {
        self.file.read().markets.keys().cloned().collect()
    }
}
