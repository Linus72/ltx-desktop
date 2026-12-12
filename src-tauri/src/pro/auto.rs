use super::{plan, protect, push_log, ProEngine};
use crate::error::{AppError, Result};
use crate::market::rounding::{round_px, round_sz};
use crate::market::universe::now_ms;
use crate::state::AppState;
use crate::trading::exec::{self, Env};
use crate::core::Core;
use crate::types::{AccountSnapshot, Automation, Candle, PlanState, PositionPlan, StopMode, TrailKind};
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
    pub(crate) fn record(&self, p: &PositionPlan, kind: &str, text: &str) {
        self.update_plan(p.id, |x| push_log(x, kind, text));
        self.journal_note(&p.coin, text);
    }

    pub(crate) async fn run_automations(self: &Arc<Self>, st: &AppState, snap: &AccountSnapshot) {
        if !crate::license::active() {
            return;
        }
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
            if a.trail != TrailKind::Off && !left.is_zero() {
                self.trail(&env, &core, &pl, &mut a, px).await;
            }
            if a != before {
                self.update_plan(pl.id, |x| x.auto = Some(a));
            }
        }
    }
}

const ATR_N: usize = 14;
const MIN_TRAIL_STEP_R: Decimal = Decimal::from_parts(1, 0, 0, false, 1);

impl ProEngine {
    async fn closed_candles(&self, core: &Core, coin: &str, interval: &str, n: usize) -> Option<Vec<Candle>> {
        let key = (coin.to_string(), interval.to_string());
        let now = now_ms();
        let iv = crate::hl::interval_ms(interval);
        if let Some((at, c)) = self.candles.lock().get(&key) {
            if now - at < iv.min(60_000) && c.len() >= n {
                return Some(c.clone());
            }
        }
        let start = now - iv * (n as i64 + 3);
        let mut c = match core.ex.candles(coin, interval, start, now).await {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(%e, coin, "Kerzen für Trailing nicht geladen");
                return None;
            }
        };
        c.retain(|x| x.t + iv <= now);
        self.candles.lock().insert(key, (now, c.clone()));
        Some(c)
    }

    /// Trailing: nativ an der Börse (Prozent, ATR) im Modus Börse, sonst lokal über `tighten_stop`.
    async fn trail(self: &Arc<Self>, env: &Env<'_>, core: &Core, pl: &PositionPlan, a: &mut Automation, px: Decimal) {
        let native = pl.mode == StopMode::Exchange && matches!(a.trail, TrailKind::Pct | TrailKind::Atr);
        let atr = if a.trail == TrailKind::Atr {
            match self.closed_candles(core, &pl.coin, &a.interval, ATR_N + 2).await.and_then(|c| plan::atr(&c, ATR_N)) {
                Some(x) => Some(x * a.atr_mult),
                None => return,
            }
        } else {
            None
        };
        if native {
            if a.trail_oid.is_some() {
                return;
            }
            let retrace = match atr {
                Some(d) => exec::Retrace::Px(d),
                None => exec::Retrace::Pct(a.trail_pct),
            };
            match exec::place_trailing(env, &pl.market_id, retrace).await {
                Ok(oid) => {
                    a.trail_oid = Some(oid);
                    let what = atr.map(|d| format!("{} Abstand", d.round_dp(6))).unwrap_or_else(|| format!("{} %", a.trail_pct));
                    self.record(pl, "trail", &format!("Trailing-Stop an der Börse gestartet ({what})"));
                }
                Err(e) => {
                    a.trail = TrailKind::Off;
                    self.record(pl, "trail", &format!("Trailing-Stop an der Börse fehlgeschlagen: {e}"));
                }
            }
            return;
        }
        let cand = match a.trail {
            TrailKind::Pct => {
                let best = plan::better(pl.is_long, a.trail_best, px);
                a.trail_best = Some(best);
                plan::trail_from(pl.is_long, best, best * a.trail_pct / Decimal::ONE_HUNDRED)
            }
            TrailKind::Atr => {
                let best = plan::better(pl.is_long, a.trail_best, px);
                a.trail_best = Some(best);
                plan::trail_from(pl.is_long, best, atr.unwrap_or_default())
            }
            TrailKind::Swing => {
                let n = a.swing_lookback.max(1) as usize;
                match self.closed_candles(core, &pl.coin, &a.interval, n).await.and_then(|c| plan::swing(&c, n, pl.is_long)) {
                    Some(x) => x,
                    None => return,
                }
            }
            TrailKind::Off => return,
        };
        if plan::tighten(pl.is_long, pl.stop, cand).is_none() {
            return;
        }
        let min_step = plan::r_distance(pl).map(|r| r * MIN_TRAIL_STEP_R).unwrap_or_default();
        if (cand - pl.stop).abs() < min_step {
            return;
        }
        if let Err(e) = self.tighten_stop(env, pl.id, cand, "Trailing").await {
            tracing::warn!(%e, coin = %pl.coin, "Trailing-Schritt fehlgeschlagen");
        }
    }
}
