use super::{plan, push_log, ProEngine};
use crate::error::{AppError, Result};
use crate::market::rounding::round_px;
use crate::trading::exec::{self, Env};
use crate::types::StopMode;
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
