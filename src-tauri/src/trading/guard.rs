use crate::tr;
use super::rules::{self, DayStats, Intent, LastTrade};
use crate::db::Db;
use crate::error::{AppError, Result};
use crate::hub::Hub;
use crate::journal::Journal;
use crate::network::Network;
use crate::types::{AccountSnapshot, AppEvent, ChecklistItem, Notice, NoticeLevel, PendingRules, RiskLock, RiskRules, RiskStatus, RulesState};
use parking_lot::Mutex;
use rust_decimal::Decimal;
use std::sync::{Arc, OnceLock};

const RULES_KEY: &str = "risk_rules";

static ENGINE: OnceLock<Arc<RiskEngine>> = OnceLock::new();

pub fn init(db: Arc<Db>, hub: Arc<Hub>) -> Arc<RiskEngine> {
    ENGINE.get_or_init(|| Arc::new(RiskEngine { db, hub, checked: Mutex::new(Vec::new()) })).clone()
}

pub fn engine() -> Option<Arc<RiskEngine>> {
    ENGINE.get().cloned()
}

#[cfg(test)]
pub fn for_test(db: Arc<Db>, hub: Arc<Hub>) -> RiskEngine {
    RiskEngine { db, hub, checked: Mutex::new(Vec::new()) }
}

fn now_ms() -> i64 {
    crate::market::universe::now_ms()
}

pub struct RiskEngine {
    db: Arc<Db>,
    hub: Arc<Hub>,
    checked: Mutex<Vec<bool>>,
}

pub fn position_risk(snap: &AccountSnapshot, p: &crate::types::Position, trades: &[crate::types::JournalTrade]) -> Option<Decimal> {
    let entry = p.entry_px?;
    let stop = snap
        .open_orders
        .iter()
        .filter(|o| o.coin == p.coin && o.is_trigger && o.is_buy != p.is_long && o.order_type.contains("Stop"))
        .filter_map(|o| o.trigger_px)
        .fold(None::<Decimal>, |best, x| {
            Some(match best {
                None => x,
                Some(b) if p.is_long => b.max(x),
                Some(b) => b.min(x),
            })
        });
    match stop {
        Some(st) => {
            let loss_side = if p.is_long { entry - st } else { st - entry };
            Some((loss_side.max(Decimal::ZERO) * p.size).round_dp(2))
        }
        None => trades.iter().find(|t| t.open && t.coin == p.coin).and_then(|t| t.risk_usd),
    }
}

impl RiskEngine {
    pub fn state(&self) -> RulesState {
        let mut st: RulesState = self.db.get(RULES_KEY).ok().flatten().unwrap_or_default();
        if let Some(p) = st.pending.clone() {
            if now_ms() >= p.effective_at || !st.active.change_lock {
                st.active = p.rules;
                st.pending = None;
                let _ = self.db.set(RULES_KEY, &st);
            }
        }
        st
    }

    pub fn rules(&self) -> RiskRules {
        self.state().active
    }

    pub fn set_rules(&self, new: RiskRules) -> Result<RulesState> {
        rules::validate(&new).map_err(AppError::Invalid)?;
        let cur = self.state();
        let now = now_ms();
        let next = if cur.active.change_lock && rules::is_loosening(&cur.active, &new) {
            let (_, end, _) = rules::day_bounds(now, cur.active.day_start_hour);
            RulesState {
                active: rules::stricter(&cur.active, &new),
                pending: Some(PendingRules { rules: new, requested_at: now, effective_at: end }),
            }
        } else {
            RulesState { active: new, pending: None }
        };
        self.db.set(RULES_KEY, &next)?;
        tracing::info!(pending = next.pending.is_some(), "Risikoregeln geändert");
        self.checked.lock().clear();
        self.hub.emit(AppEvent::RiskChanged);
        Ok(next)
    }

    fn lock_key(net: Network, acc: &str) -> String {
        format!("risk_lock:{}:{}", net.as_str(), acc.to_lowercase())
    }

    pub fn lock_until_day_end(&self, net: Network, acc: &str, reason: &str) -> i64 {
        let now = now_ms();
        let (_, end, _) = rules::day_bounds(now, self.rules().day_start_hour);
        self.set_lock(net, acc, &RiskLock { kind: "fernbedienung".into(), reason: reason.into(), since: now, until: end });
        self.lock(net, acc).map(|l| l.until).unwrap_or(end)
    }

    pub fn lock(&self, net: Network, acc: &str) -> Option<RiskLock> {
        let key = Self::lock_key(net, acc);
        let l: RiskLock = self.db.get(&key).ok().flatten()?;
        if l.until <= now_ms() {
            let _ = self.db.delete(&key);
            return None;
        }
        Some(l)
    }

    fn set_lock(&self, net: Network, acc: &str, l: &RiskLock) {
        if let Some(cur) = self.lock(net, acc) {
            if cur.until >= l.until {
                return;
            }
        }
        let _ = self.db.set(&Self::lock_key(net, acc), l);
        tracing::warn!(kind = %l.kind, until = l.until, "Risiko-Sperre");
        if l.kind == "tageslimit" {
            crate::remote::alarm(crate::remote::AlarmKind::DailyLimit, "Tageslimit erreicht", &format!("{} Gesperrt bis {}, nur Reduce-only.", l.reason, rules::clock(l.until)));
        }
        self.hub.emit(AppEvent::Notice(Notice {
            level: NoticeLevel::Error,
            title: tr!("Handel gesperrt"),
            body: tr!("{} Bis {} Uhr ist nur Reduce-only erlaubt.", l.reason, rules::clock(l.until)),
        }));
        self.hub.emit(AppEvent::RiskChanged);
    }

    pub fn set_checklist(&self, checked: Vec<bool>) {
        *self.checked.lock() = checked;
        self.hub.emit(AppEvent::RiskChanged);
    }

    fn checklist(&self, r: &RiskRules) -> (Vec<ChecklistItem>, bool) {
        let c = self.checked.lock();
        let items: Vec<ChecklistItem> =
            r.checklist.iter().enumerate().map(|(i, t)| ChecklistItem { text: t.clone(), checked: c.get(i).copied().unwrap_or(false) }).collect();
        let ready = items.iter().all(|i| i.checked);
        (items, ready)
    }

    pub fn day_stats(&self, net: Network, acc: &str, snap: &AccountSnapshot, r: &RiskRules) -> (DayStats, Vec<String>) {
        let now = now_ms();
        let (start, _, _) = rules::day_bounds(now, r.day_start_hour);
        let trades = Journal::trades(&self.db, net, acc, start - 30 * 86_400_000, now);
        let mut s = DayStats::default();
        let mut notes = Vec::new();
        for t in &trades {
            if t.opened_at >= start {
                s.trades_today += 1;
            }
            if let (false, Some(c)) = (t.open, t.closed_at) {
                if c >= start {
                    s.realized_usd += t.pnl_usd.unwrap_or_default();
                }
            }
        }
        let mut closed: Vec<_> = trades.iter().filter(|t| !t.open && t.closed_at.is_some()).collect();
        closed.sort_by_key(|t| std::cmp::Reverse(t.closed_at));
        for t in &closed {
            if t.pnl_usd.unwrap_or_default() < Decimal::ZERO {
                s.loss_streak += 1;
            } else {
                break;
            }
        }
        if let Some(t) = closed.first() {
            s.last = Some(LastTrade {
                closed_at: t.closed_at.unwrap_or_default(),
                pnl: t.pnl_usd.unwrap_or_default(),
                notional: t.entry_px * t.size,
                risk: t.risk_usd,
                by_stop: t.exit_reason.as_deref() == Some("Stop"),
            });
        }
        for p in snap.positions.iter().filter(|p| p.entry_px.is_some()) {
            match position_risk(snap, p, &trades) {
                Some(x) => s.open_risk_usd += x,
                None => notes.push(tr!("{}: Position ohne Stop, offenes Risiko unbekannt", p.coin)),
            }
        }
        (s, notes)
    }

    pub fn risk_map(&self, net: Network, acc: &str, snap: &AccountSnapshot) -> std::collections::HashMap<String, Option<Decimal>> {
        let now = now_ms();
        let trades = Journal::trades(&self.db, net, acc, now - 60 * 86_400_000, now);
        snap.positions.iter().map(|p| (p.market_id.clone(), position_risk(snap, p, &trades))).collect()
    }

    pub fn status(&self, net: Network, acc: Option<&str>, snap: &AccountSnapshot) -> RiskStatus {
        let st = self.state();
        let r = st.active.clone();
        let now = now_ms();
        let (_, end, key) = rules::day_bounds(now, r.day_start_hour);
        let (stats, notes) = match acc {
            Some(a) => self.day_stats(net, a, snap, &r),
            None => (DayStats::default(), vec![]),
        };
        let (checklist, ready) = self.checklist(&r);
        let in_r = r.daily_loss_in_r && r.risk_usd > Decimal::ZERO;
        RiskStatus {
            lock: acc.and_then(|a| self.lock(net, a)),
            day_key: key,
            day_ends_at: end,
            realized_usd: stats.realized_usd.round_dp(2),
            realized_r: (r.risk_usd > Decimal::ZERO).then(|| (stats.realized_usd / r.risk_usd).round_dp(2)),
            open_risk_usd: stats.open_risk_usd.round_dp(2),
            loss_used: rules::loss_used(&r, &stats).round_dp(2),
            loss_limit: r.daily_loss.then_some(r.daily_loss_limit),
            loss_unit: if in_r { "R" } else { "USD" }.into(),
            trades_today: stats.trades_today,
            max_trades: r.max_trades.then_some(r.max_trades_per_day),
            loss_streak: stats.loss_streak,
            streak_max: r.loss_streak.then_some(r.loss_streak_max),
            checklist,
            checklist_ready: ready || !r.checklist_on,
            in_hours: rules::in_hours(&r, now),
            notes,
            rules: r,
            pending: st.pending,
        }
    }

    pub fn check_order(&self, net: Network, acc: &str, snap: &AccountSnapshot, it: &Intent) -> Result<Vec<String>> {
        let r = self.rules();
        let (stats, _) = self.day_stats(net, acc, snap, &r);
        let lock = self.lock(net, acc);
        let (_, ready) = self.checklist(&r);
        let now = now_ms();
        let news = if r.news_lock && !it.reduce_only && !it.market_id.is_empty() && crate::license::active() {
            crate::calendar::hit(&self.db, r.news_before_min, r.news_after_min, &it.market_id, &it.coin, now)
        } else {
            None
        };
        match rules::evaluate(&r, &stats, lock.as_ref(), it, ready, now) {
            Ok(v) => {
                if let Some(e) = &news {
                    let msg = rules::news_message(e, now);
                    if r.news_block {
                        return Err(AppError::Risk(msg));
                    }
                    self.hub.emit(AppEvent::Notice(Notice { level: NoticeLevel::Warning, title: "Nachrichtensperre".into(), body: msg }));
                }
                if r.corr_risk && !it.reduce_only && !it.market_id.is_empty() {
                    let risks = self.risk_map(net, acc, snap);
                    let legs: Vec<rules::CorrLeg> = snap
                        .positions
                        .iter()
                        .map(|p| rules::CorrLeg {
                            name: p.coin.clone(),
                            same_dir_corr: crate::report::corr::corr(net, &it.coin, &p.coin).map(|c| if p.is_long == it.is_buy { c } else { -c }),
                            risk: risks.get(&p.market_id).copied().flatten(),
                        })
                        .collect();
                    let cv = rules::correlated_risk(&r, it, &legs);
                    if let Some(msg) = cv.over {
                        if r.corr_block {
                            return Err(AppError::Risk(msg));
                        }
                        self.hub.emit(AppEvent::Notice(Notice { level: NoticeLevel::Warning, title: "Korreliertes Risiko".into(), body: msg }));
                    }
                    if !cv.notes.is_empty() {
                        self.hub.emit(AppEvent::Notice(Notice { level: NoticeLevel::Info, title: "Korreliertes Risiko".into(), body: cv.notes.join(" · ") }));
                    }
                }
                if !v.tilt.is_empty() {
                    self.hub.emit(AppEvent::Notice(Notice {
                        level: NoticeLevel::Warning,
                        title: tr!("Tilt-Warnung"),
                        body: v.tilt.join(" · "),
                    }));
                }
                Ok(v.tilt)
            }
            Err(rej) => {
                if let Some(l) = rej.lock {
                    self.set_lock(net, acc, &l);
                }
                Err(AppError::Risk(rej.reason))
            }
        }
    }

    pub fn check_stop_move(&self, net: Network, acc: &str, is_long: bool, old: Decimal, new: Decimal) -> Result<()> {
        let r = self.rules();
        if !r.tilt || !rules::stop_moved_away(is_long, old, new) {
            return Ok(());
        }
        let msg = tr!("Stop wird weiter vom Einstieg weg verschoben");
        if r.tilt_pause {
            let now = now_ms();
            let until = now + i64::from(r.tilt_pause_min) * 60_000;
            self.set_lock(net, acc, &RiskLock { kind: "tilt".into(), reason: tr!("Tilt erkannt: {}", msg), since: now, until });
            return Err(AppError::Risk(tr!("{}. Pause bis {}.", msg, rules::clock(until))));
        }
        self.hub.emit(AppEvent::Notice(Notice { level: NoticeLevel::Warning, title: tr!("Tilt-Warnung"), body: msg }));
        Ok(())
    }

    pub fn after_order(&self) {
        self.checked.lock().clear();
        self.hub.emit(AppEvent::RiskChanged);
    }

    pub fn on_trade_closed(&self, net: Network, acc: &str) {
        let r = self.rules();
        let (stats, _) = self.day_stats(net, acc, &AccountSnapshot::default(), &r);
        if let Some(l) = rules::lock_after_close(&r, &stats, now_ms()) {
            self.set_lock(net, acc, &l);
        }
        self.hub.emit(AppEvent::RiskChanged);
    }
}
