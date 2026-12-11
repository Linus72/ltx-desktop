use super::{plan, protect, push_log, ProEngine};
use crate::error::{AppError, Result};
use crate::market::rounding::{round_px, round_sz};
use crate::market::universe::now_ms;
use crate::state::AppState;
use crate::trading::exec::{self, Env};
use crate::types::{AccountSnapshot, Automation, PlanState, PositionPlan, StopMode};
use rust_decimal::prelude::*;
use std::sync::Arc;

impl ProEngine {
    /// Einzige Stelle, an der Automationen Stops verschieben: nur in Gewinnrichtung, nie weiter weg.
    pub async fn tighten_stop(self: &Arc<Self>, env: &Env<'_>, id: i64, new: Decimal, why: &str) -> Result<bool> {
        let pl = self.plans.read().iter().find(|p| p.id == id).cloned().ok_or_else(|| AppError::Invalid("Plan fehlt".into()))?;
        let m = env.uni.market(&pl.market_id).ok_or_else(|| AppError::UnknownMarket(pl.market_id.clone()))?;
        let new = round_px(&m, new, RoundingStrategy::MidpointNearestEven);
        let Some(new) = plan::tighten(pl.is_long, pl.stop, new) else { return Ok(false) };
        if let Some(mk) = env.uni.ctx(&m.id).and_then(|c| c.mark_px) {
            if plan::stop_hit(pl.is_long, new, mk) {
                return Ok(false);
            }
        }
        let old = pl.stop;
        let text = format!("{why}: Stop {old} → {new}");
        match pl.mode {
            StopMode::Stealth => {
                self.update_plan(id, |x| {
                    x.stop = new;
                    push_log(x, "stop", &text);
                });
                let step = match (pl.emergency, pl.emergency_oid, pl.emergency_gap, pl.entry, plan::r_distance(&pl)) {
                    (Some(cur), Some(oid), Some(gap), Some(entry), Some(r)) => {
                        plan::emergency_step(pl.is_long, entry, new, cur, gap, r).map(|c| (oid, cur, c))
                    }
                    _ => None,
                };
                if let Some((oid, cur, cand)) = step {
                    match exec::modify(env, oid, None, Some(cand), None).await {
                        Ok(r) if r.ok => {
                            let t = format!("Notfall-Stop nachgezogen: {cur} → {cand}");
                            self.update_plan(id, |x| push_log(x, "emergency", &t));
                            self.journal_note(&pl.coin, &t);
                        }
                        Ok(r) => tracing::warn!(msg = %r.message, "Notfall-Stop nicht nachgezogen"),
                        Err(e) => tracing::warn!(%e, "Notfall-Stop nicht nachgezogen"),
                    }
                }
            }
            StopMode::Exchange => {
                let oid = pl.stop_oid.ok_or_else(|| AppError::Invalid("Stop an der Börse fehlt".into()))?;
                let r = exec::modify(env, oid, None, Some(new), None).await?;
                if !r.ok {
                    return Err(AppError::Invalid(r.message));
                }
                self.update_plan(id, |x| {
                    x.stop = new;
                    push_log(x, "stop", &text);
                });
            }
        }
        self.journal_note(&pl.coin, &text);
        Ok(true)
    }
}

fn entry_time(p: &PositionPlan) -> i64 {
    p.log.iter().find(|e| e.kind == "entry").map(|e| e.time).unwrap_or(p.created_at)
}

impl ProEngine {
    fn record(&self, p: &PositionPlan, kind: &str, text: &str) {
        self.update_plan(p.id, |x| push_log(x, kind, text));
        self.journal_note(&p.coin, text);
    }

    pub(crate) async fn run_automations(self: &Arc<Self>, st: &AppState, snap: &AccountSnapshot) {
        let core = st.core();
        if !core.hl.ws.is_connected() {
            return;
        }
        let settings = st.settings();
        let now = now_ms();
        let plans: Vec<PositionPlan> = self.open_plans().into_iter().filter(|p| p.state == PlanState::Active && p.auto.is_some()).collect();
        for pl in plans {
            let Some(pos) = snap.positions.iter().find(|x| x.coin == pl.coin && x.is_long == pl.is_long) else { continue };
            if self.busy.lock().contains(&pl.id) {
                continue;
            }
            let (Some(px), Some(entry)) = (self.price(st, &core, &pl, false), pl.entry) else { continue };
            let Some(r) = plan::r_multiple(&pl, px) else { continue };
            let Some(m) = core.universe.market(&pl.market_id) else { continue };
            let before: Automation = pl.auto.clone().unwrap_or_default();
            let mut a = before.clone();
            let b = protect::book(st, &pl.market_id);
            let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: b.as_ref() };
            if r > a.best_r {
                a.best_r = r.round_dp(2);
            }
            if a.breakeven && !a.be_done && r >= a.be_at_r {
                let be = plan::breakeven_px(pl.is_long, entry, a.be_buffer_bps);
                match self.tighten_stop(&env, pl.id, be, &format!("Einstand bei {} R", a.be_at_r)).await {
                    Ok(_) => a.be_done = true,
                    Err(e) => tracing::warn!(%e, coin = %pl.coin, "Einstand nicht gesetzt"),
                }
            }
            let mut left = pos.size;
            for i in 0..a.partials.len() {
                let part = a.partials[i].clone();
                if part.done || r < part.at_r || left.is_zero() {
                    continue;
                }
                let sz = round_sz(&m, pl.initial_size * part.pct / Decimal::ONE_HUNDRED).min(left);
                a.partials[i].done = true;
                if sz.is_zero() {
                    continue;
                }
                let text = format!("Teilverkauf {} % bei {} R ({sz} @ ~{px})", part.pct, part.at_r);
                match exec::exit_ioc(&env, &pl.market_id, Some(sz), px, pl.slippage_pct).await {
                    Ok(res) if res.ok => {
                        left -= sz;
                        self.record(&pl, "partial", &text);
                    }
                    Ok(res) => self.record(&pl, "partial", &format!("{text} fehlgeschlagen: {}", res.message)),
                    Err(e) => self.record(&pl, "partial", &format!("{text} fehlgeschlagen: {e}")),
                }
            }
            if let Some(min) = a.time_stop_min.filter(|_| !a.time_done) {
                if now - entry_time(&pl) > i64::from(min) * 60_000 && a.best_r < a.time_stop_r {
                    a.time_done = true;
                    let text = format!("Zeit-Stop nach {min} min ohne +{} R", a.time_stop_r);
                    match exec::exit_ioc(&env, &pl.market_id, None, px, pl.slippage_pct).await {
                        Ok(res) if res.ok => self.record(&pl, "time", &text),
                        Ok(res) => self.alarm("Zeit-Stop fehlgeschlagen", &format!("{}: {}", pl.coin, res.message)),
                        Err(e) => self.alarm("Zeit-Stop fehlgeschlagen", &format!("{}: {e}", pl.coin)),
                    }
                }
            }
            if a != before {
                self.update_plan(pl.id, |x| x.auto = Some(a));
            }
        }
    }
}
