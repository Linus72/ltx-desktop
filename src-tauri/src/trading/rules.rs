use crate::tr;
use crate::market::rounding;
use crate::types::{Market, RiskLock, RiskRules};
use chrono::{Datelike, Duration as CDur, Local, NaiveTime, TimeZone, Timelike};
use rust_decimal::Decimal;

const MIN: i64 = 60_000;
pub const TILT_AFTER_LOSS_MS: i64 = 15 * MIN;
pub const TILT_REENTRY_MS: i64 = 60_000;

pub fn size_for_risk(m: &Market, risk_usd: Decimal, entry: Decimal, stop: Decimal) -> Option<Decimal> {
    let dist = (entry - stop).abs();
    if dist.is_zero() || risk_usd <= Decimal::ZERO {
        return None;
    }
    let sz = rounding::round_sz(m, risk_usd / dist);
    (!sz.is_zero()).then_some(sz)
}

pub fn stop_side_ok(is_long: bool, entry: Decimal, stop: Decimal) -> bool {
    if is_long {
        stop < entry
    } else {
        stop > entry
    }
}

pub fn stop_moved_away(is_long: bool, old_stop: Decimal, new_stop: Decimal) -> bool {
    if is_long {
        new_stop < old_stop
    } else {
        new_stop > old_stop
    }
}

pub fn day_bounds(now_ms: i64, start_hour: u8) -> (i64, i64, String) {
    let now = Local.timestamp_millis_opt(now_ms).single().unwrap_or_else(Local::now);
    let h = u32::from(start_hour.min(23));
    let at = |d: chrono::NaiveDate| {
        let naive = d.and_time(NaiveTime::from_hms_opt(h, 0, 0).unwrap_or_default());
        Local
            .from_local_datetime(&naive)
            .earliest()
            .or_else(|| Local.from_local_datetime(&(naive + CDur::hours(1))).earliest())
            .map(|t| t.timestamp_millis())
            .unwrap_or_else(|| naive.and_utc().timestamp_millis())
    };
    let mut day = now.date_naive();
    if now_ms < at(day) {
        day -= CDur::days(1);
    }
    let start = at(day);
    let end = at(day + CDur::days(1));
    (start, end, day.format("%Y-%m-%d").to_string())
}

fn minutes(hhmm: &str) -> Option<u32> {
    let (h, m) = hhmm.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

pub fn in_hours(r: &RiskRules, now_ms: i64) -> bool {
    if !r.hours {
        return true;
    }
    let now = Local.timestamp_millis_opt(now_ms).single().unwrap_or_else(Local::now);
    let wd = now.weekday().number_from_monday() as u8;
    let prev = if wd == 1 { 7 } else { wd - 1 };
    let day_ok = |d: u8| r.weekdays.contains(&d);
    let cur = now.hour() * 60 + now.minute();
    match (minutes(&r.hours_start), minutes(&r.hours_end)) {
        (Some(a), Some(b)) if a < b => day_ok(wd) && cur >= a && cur < b,
        (Some(a), Some(b)) if a > b => (cur >= a && day_ok(wd)) || (cur < b && day_ok(prev)),
        _ => day_ok(wd),
    }
}

pub fn validate(r: &RiskRules) -> Result<(), String> {
    if r.risk_usd <= Decimal::ZERO {
        return Err(tr!("Risiko pro Trade muss größer als 0 sein"));
    }
    if r.daily_loss_limit <= Decimal::ZERO {
        return Err(tr!("Tageslimit muss größer als 0 sein"));
    }
    if r.max_leverage == 0 || r.max_trades_per_day == 0 || r.loss_streak_max == 0 {
        return Err(tr!("Grenzen müssen mindestens 1 sein"));
    }
    if r.hours && (minutes(&r.hours_start).is_none() || minutes(&r.hours_end).is_none()) {
        return Err(tr!("Handelszeiten im Format HH:MM angeben"));
    }
    if r.day_start_hour > 23 {
        return Err(tr!("Tagesbeginn 0 bis 23 Uhr"));
    }
    if r.checklist.iter().any(|c| c.trim().is_empty()) {
        return Err(tr!("Leere Checklisten-Punkte entfernen"));
    }
    Ok(())
}

fn window_within(new_r: &RiskRules, old: &RiskRules) -> bool {
    match (minutes(&new_r.hours_start), minutes(&new_r.hours_end), minutes(&old.hours_start), minutes(&old.hours_end)) {
        (Some(a), Some(b), Some(c), Some(d)) if a < b && c < d => a >= c && b <= d,
        _ => new_r.hours_start == old.hours_start && new_r.hours_end == old.hours_end,
    }
}

pub fn stricter(old: &RiskRules, new: &RiskRules) -> RiskRules {
    let mut out = new.clone();
    out.fixed_risk = old.fixed_risk || new.fixed_risk;
    out.require_stop = old.require_stop || new.require_stop;
    out.daily_loss = old.daily_loss || new.daily_loss;
    out.max_trades = old.max_trades || new.max_trades;
    out.loss_streak = old.loss_streak || new.loss_streak;
    out.max_lev = old.max_lev || new.max_lev;
    out.hours = old.hours || new.hours;
    out.tilt = old.tilt || new.tilt;
    out.tilt_pause = old.tilt_pause || new.tilt_pause;
    out.checklist_on = old.checklist_on || new.checklist_on;
    out.change_lock = old.change_lock || new.change_lock;
    out.news_lock = old.news_lock || new.news_lock;
    if old.news_lock {
        out.news_before_min = old.news_before_min.max(new.news_before_min);
        out.news_after_min = old.news_after_min.max(new.news_after_min);
        out.news_block = old.news_block || new.news_block;
    }
    out.corr_risk = old.corr_risk || new.corr_risk;
    if old.corr_risk {
        out.corr_threshold = old.corr_threshold.min(new.corr_threshold);
        out.corr_max_r = old.corr_max_r.min(new.corr_max_r);
        out.corr_block = old.corr_block || new.corr_block;
    }
    if old.fixed_risk || (old.daily_loss && old.daily_loss_in_r) {
        out.risk_usd = old.risk_usd.min(new.risk_usd);
    }
    if old.daily_loss {
        if old.daily_loss_in_r != new.daily_loss_in_r {
            out.daily_loss_in_r = old.daily_loss_in_r;
            out.daily_loss_limit = old.daily_loss_limit;
        } else {
            out.daily_loss_limit = old.daily_loss_limit.min(new.daily_loss_limit);
        }
    }
    if old.max_trades {
        out.max_trades_per_day = old.max_trades_per_day.min(new.max_trades_per_day);
    }
    if old.loss_streak {
        out.loss_streak_max = old.loss_streak_max.min(new.loss_streak_max);
        out.loss_streak_pause_min = old.loss_streak_pause_min.max(new.loss_streak_pause_min);
    }
    if old.max_lev {
        out.max_leverage = old.max_leverage.min(new.max_leverage);
    }
    if old.hours {
        if !window_within(new, old) {
            out.hours_start = old.hours_start.clone();
            out.hours_end = old.hours_end.clone();
        }
        if !new.weekdays.iter().all(|d| old.weekdays.contains(d)) {
            out.weekdays = old.weekdays.clone();
        }
    }
    if old.tilt_pause {
        out.tilt_pause_min = old.tilt_pause_min.max(new.tilt_pause_min);
    }
    if old.checklist_on && !old.checklist.iter().all(|c| new.checklist.contains(c)) {
        out.checklist = old.checklist.clone();
    }
    if old.daily_loss || old.max_trades {
        out.day_start_hour = old.day_start_hour;
    }
    out
}

pub fn is_loosening(old: &RiskRules, new: &RiskRules) -> bool {
    let tightened = stricter(old, new);
    &tightened != new
}

#[derive(Debug, Clone, Default)]
pub struct DayStats {
    pub realized_usd: Decimal,
    pub open_risk_usd: Decimal,
    pub trades_today: u32,
    pub loss_streak: u32,
    pub last: Option<LastTrade>,
}

#[derive(Debug, Clone)]
pub struct LastTrade {
    pub closed_at: i64,
    pub pnl: Decimal,
    pub notional: Decimal,
    pub risk: Option<Decimal>,
    pub by_stop: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Intent {
    pub reduce_only: bool,
    pub perp: bool,
    pub is_buy: bool,
    pub entry: Decimal,
    pub stop: Option<Decimal>,
    pub size: Decimal,
    pub leverage: Option<u32>,
    pub margin: Option<Decimal>,
    pub free_margin: Option<Decimal>,
    pub adds_to_position: bool,
    pub twap: bool,
    pub stealth: bool,
    pub emergency: Option<Decimal>,
    pub market_id: String,
    pub coin: String,
}

impl Intent {
    pub fn notional(&self) -> Decimal {
        self.entry * self.size
    }

    pub fn risk(&self) -> Option<Decimal> {
        self.stop.map(|s| (self.entry - s).abs() * self.size)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Verdict {
    pub tilt: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Reject {
    pub reason: String,
    pub lock: Option<RiskLock>,
}

fn reject(reason: impl Into<String>) -> Reject {
    Reject { reason: reason.into(), lock: None }
}

pub fn loss_used(r: &RiskRules, s: &DayStats) -> Decimal {
    let usd = (-s.realized_usd).max(Decimal::ZERO) + s.open_risk_usd;
    if r.daily_loss_in_r && r.risk_usd > Decimal::ZERO {
        usd / r.risk_usd
    } else {
        usd
    }
}

fn to_unit(r: &RiskRules, usd: Decimal) -> Decimal {
    if r.daily_loss_in_r && r.risk_usd > Decimal::ZERO {
        usd / r.risk_usd
    } else {
        usd
    }
}

pub fn clock(ms: i64) -> String {
    Local.timestamp_millis_opt(ms).single().map(|t| t.format("%H:%M").to_string()).unwrap_or_default()
}

pub struct CorrLeg {
    pub name: String,
    pub same_dir_corr: Option<Decimal>,
    pub risk: Option<Decimal>,
}

#[derive(Debug, Default)]
pub struct CorrVerdict {
    pub over: Option<String>,
    pub notes: Vec<String>,
}

pub fn correlated_risk(r: &RiskRules, it: &Intent, legs: &[CorrLeg]) -> CorrVerdict {
    let mut v = CorrVerdict::default();
    if !r.corr_risk || it.reduce_only || r.risk_usd <= Decimal::ZERO {
        return v;
    }
    let mut total = match it.risk() {
        Some(x) => x,
        None => {
            v.notes.push(tr!("Neue Order ohne Stop, ihr Risiko zählt nicht mit"));
            Decimal::ZERO
        }
    };
    let mut names = Vec::new();
    for l in legs {
        match (l.same_dir_corr, l.risk) {
            (Some(c), Some(x)) if c >= r.corr_threshold => {
                total += x;
                names.push(format!("{} ({c})", l.name));
            }
            (Some(c), None) if c >= r.corr_threshold => v.notes.push(tr!("{}: korreliert, aber ohne Stop, Risiko unbekannt", l.name)),
            (None, _) => v.notes.push(tr!("{}: Korrelation unbekannt", l.name)),
            _ => {}
        }
    }
    let in_r = total / r.risk_usd;
    if in_r > r.corr_max_r {
        let (total_r, max_r) = (in_r.round_dp(2), r.corr_max_r.normalize());
        v.over = Some(if names.is_empty() {
            tr!("Korreliertes Risiko {} R über {} R", total_r, max_r)
        } else {
            tr!("Korreliertes Risiko {} R über {} R mit {}", total_r, max_r, names.join(", "))
        });
    }
    v
}

pub fn news_message(e: &crate::types::CalendarEvent, now: i64) -> String {
    if e.time >= now {
        tr!("Nachrichtensperre: {} um {}", e.title, clock(e.time))
    } else {
        tr!("Nachrichtensperre: {} seit {}", e.title, clock(e.time))
    }
}

pub fn evaluate(
    r: &RiskRules,
    s: &DayStats,
    lock: Option<&RiskLock>,
    it: &Intent,
    checklist_ready: bool,
    now: i64,
) -> Result<Verdict, Reject> {
    if it.reduce_only {
        return Ok(Verdict::default());
    }
    if let Some(l) = lock.filter(|l| l.until > now) {
        return Err(reject(tr!("Gesperrt bis {}: {}. Nur Reduce-only ist erlaubt.", clock(l.until), l.reason)));
    }
    if !in_hours(r, now) {
        return Err(reject(tr!("Außerhalb der Handelszeiten ({}–{} Uhr)", r.hours_start, r.hours_end)));
    }
    if !it.perp {
        return Ok(Verdict::default());
    }
    if r.checklist_on && !r.checklist.is_empty() && !checklist_ready {
        return Err(reject(tr!("Checkliste zuerst vollständig abhaken")));
    }
    if r.require_stop {
        if it.twap {
            return Err(reject(tr!("TWAP kann keinen Stop-Loss an der Börse tragen. Bitte Limit- oder Market-Order mit Stop nutzen.")));
        }
        if it.stop.is_none() {
            return Err(reject(tr!("Order ohne Stop-Loss wird nicht signiert. Bitte einen Stop setzen.")));
        }
        if it.stealth && it.emergency.is_none() {
            return Err(reject(tr!("Stealth: Lokaler Stop und Notfall-Stop an der Börse sind Pflicht.")));
        }
    }
    if let Some(stop) = it.stop {
        if !stop_side_ok(it.is_buy, it.entry, stop) {
            return Err(reject(tr!("Stop liegt auf der falschen Seite des Einstiegs")));
        }
    }
    if r.fixed_risk {
        let Some(risk) = it.risk() else {
            return Err(reject(tr!("Festes Risiko braucht einen Stop, um die Größe zu berechnen")));
        };
        let cap = r.risk_usd * Decimal::new(1005, 3);
        if risk > cap {
            return Err(reject(tr!(
                "Risiko {} USD über dem festen Risiko von {} USD. Größe nach Risiko übernehmen.",
                risk.round_dp(2),
                r.risk_usd
            )));
        }
    }
    if let (Some(m), Some(free)) = (it.margin, it.free_margin) {
        if m > free {
            return Err(reject(tr!("Margin reicht nicht: {} USD nötig, {} USD frei", m.round_dp(2), free.round_dp(2))));
        }
    }
    if r.max_lev {
        if let Some(lev) = it.leverage.filter(|l| *l > r.max_leverage) {
            return Err(reject(tr!("Hebel {}x über der Regel von {}x", lev, r.max_leverage)));
        }
    }
    if r.daily_loss {
        let used = loss_used(r, s);
        let new_risk = to_unit(r, it.risk().unwrap_or_else(|| it.notional()));
        if used >= r.daily_loss_limit {
            return Err(reject(tr!("Tageslimit erreicht. Nur Reduce-only bis zum nächsten Handelstag.")));
        }
        if used + new_risk > r.daily_loss_limit {
            return Err(reject(tr!(
                "Order würde das Tageslimit überschreiten: {} + {} > {}",
                used.round_dp(2),
                new_risk.round_dp(2),
                r.daily_loss_limit
            )));
        }
    }
    if r.max_trades && !it.adds_to_position && s.trades_today >= r.max_trades_per_day {
        return Err(reject(tr!("Maximal {} Trades pro Tag erreicht", r.max_trades_per_day)));
    }
    if r.loss_streak && s.loss_streak >= r.loss_streak_max {
        if let Some(last) = &s.last {
            let until = last.closed_at + i64::from(r.loss_streak_pause_min) * MIN;
            if until > now {
                return Err(reject(tr!("{} Verluste in Folge: Pause bis {}", s.loss_streak, clock(until))));
            }
        }
    }
    let mut tilt = Vec::new();
    if r.tilt {
        if let Some(last) = &s.last {
            let since = now - last.closed_at;
            if last.pnl < Decimal::ZERO && since < TILT_AFTER_LOSS_MS {
                let bigger = match (it.risk(), last.risk) {
                    (Some(a), Some(b)) => a > b,
                    _ => it.notional() > last.notional,
                };
                if bigger {
                    tilt.push(tr!("Größere Position direkt nach einem Verlust"));
                }
            }
            if last.by_stop && since < TILT_REENTRY_MS {
                tilt.push(tr!("Wiedereinstieg weniger als 60 s nach einem Stop"));
            }
        }
        if !tilt.is_empty() && r.tilt_pause {
            let until = now + i64::from(r.tilt_pause_min) * MIN;
            let reason = tr!("Tilt erkannt: {}", tilt.join(", "));
            return Err(Reject {
                reason: tr!("{}. Pause bis {}.", reason, clock(until)),
                lock: Some(RiskLock { kind: "tilt".into(), reason, since: now, until }),
            });
        }
    }
    Ok(Verdict { tilt })
}

pub fn lock_after_close(r: &RiskRules, s: &DayStats, now: i64) -> Option<RiskLock> {
    if r.daily_loss {
        let realized = to_unit(r, (-s.realized_usd).max(Decimal::ZERO));
        if realized >= r.daily_loss_limit {
            let (_, end, _) = day_bounds(now, r.day_start_hour);
            return Some(RiskLock {
                kind: "tageslimit".into(),
                reason: tr!("Tageslimit von {} {} erreicht", r.daily_loss_limit, if r.daily_loss_in_r { "R" } else { "USD" }),
                since: now,
                until: end,
            });
        }
    }
    if r.loss_streak && s.loss_streak >= r.loss_streak_max {
        return Some(RiskLock {
            kind: "verlustserie".into(),
            reason: tr!("{} Verluste in Folge", s.loss_streak),
            since: now,
            until: now + i64::from(r.loss_streak_pause_min) * MIN,
        });
    }
    None
}
