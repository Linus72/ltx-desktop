use super::{protect, push_log, ProEngine};
use crate::error::{AppError, Result};
use crate::market::universe::now_ms;
use crate::state::AppState;
use crate::trading::exec::{self, Env};
use crate::types::{NoticeLevel, OrderStatusView, PlanState, StopMode};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

pub const EXIT_BUDGET: Duration = Duration::from_secs(8);

impl ProEngine {
    pub fn has_stealth(&self) -> bool {
        self.plans.read().iter().any(|p| p.mode == StopMode::Stealth && p.state != PlanState::Closed)
    }

    /// Wandelt einen Stealth-Plan in echte Börsen-Stops um: erst Stop und Ziel an die Börse, dann Notfall-Stop stornieren.
    pub async fn materialize(self: &Arc<Self>, env: &Env<'_>, id: i64, why: &str) -> Result<()> {
        let pl = self.plans.read().iter().find(|p| p.id == id).cloned().ok_or_else(|| AppError::Invalid("Plan nicht gefunden".into()))?;
        if pl.mode != StopMode::Stealth {
            return Ok(());
        }
        if !self.busy_begin(id) {
            return Err(AppError::Invalid(format!("{}: Plan wird gerade bearbeitet", pl.coin)));
        }
        let res = exec::place_tpsl(env, &pl.market_id, Some(pl.stop), pl.take_profit).await;
        let out = match res {
            Ok(r) if r.ok => {
                let stop_oid = match r.statuses.first() {
                    Some(OrderStatusView::Resting { oid }) if *oid > 0 => Some(*oid),
                    _ => None,
                };
                if let Some(oid) = pl.emergency_oid {
                    if let Err(e) = exec::cancel(env, &[oid]).await {
                        tracing::debug!(%e, "Notfall-Stop beim Materialisieren nicht storniert");
                    }
                }
                self.placed.lock().insert(id, now_ms());
                let text = format!("Materialisiert ({why}): Stop @ {} an der Börse", pl.stop);
                self.update_plan(id, |x| {
                    x.mode = StopMode::Exchange;
                    x.stop_oid = stop_oid;
                    x.emergency_oid = None;
                    x.emergency = None;
                    push_log(x, "materialize", &text);
                });
                self.journal_note(&pl.coin, &text);
                Ok(())
            }
            Ok(r) => Err(AppError::Invalid(r.message)),
            Err(e) => Err(e),
        };
        if let Err(e) = &out {
            let text = format!("Materialisieren fehlgeschlagen ({why}): {e}. Notfall-Stop bleibt.");
            self.update_plan(id, |x| push_log(x, "materialize", &text));
        }
        self.busy_end(id);
        out
    }

    pub async fn materialize_all(self: &Arc<Self>, st: &AppState, why: &str) -> (u32, Vec<String>) {
        let core = st.core();
        let settings = st.settings();
        let ids: Vec<i64> =
            self.open_plans().iter().filter(|p| p.mode == StopMode::Stealth && p.state == PlanState::Active).map(|p| p.id).collect();
        let mut ok = 0;
        let mut errors = Vec::new();
        for id in ids {
            let market = self.plans.read().iter().find(|p| p.id == id).map(|p| p.market_id.clone()).unwrap_or_default();
            let b = protect::book(st, &market);
            let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: b.as_ref() };
            match self.materialize(&env, id, why).await {
                Ok(()) => ok += 1,
                Err(e) => errors.push(e.to_string()),
            }
        }
        if ok > 0 || !errors.is_empty() {
            tracing::info!(ok, failed = errors.len(), why, "Stealth-Stops materialisiert");
        }
        self.emit();
        (ok, errors)
    }

    pub(crate) async fn on_reconnected(self: &Arc<Self>, st: &AppState, outage_ms: i64) {
        if !materialize_due(outage_ms, st.settings().pro.materialize_after_secs) || !self.has_stealth() {
            return;
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
        let (ok, errors) = self.materialize_all(st, "Verbindungsausfall").await;
        let secs = outage_ms / 1000;
        if errors.is_empty() {
            self.notify(NoticeLevel::Warning, "Stops an die Börse gelegt", &format!("Nach {secs} s Ausfall: {ok} Stealth-Stop(s) materialisiert"));
        } else {
            self.alarm("Materialisieren fehlgeschlagen", &errors.join(" · "));
        }
    }

    /// Vor dem Beenden: höchstens acht Sekunden, danach beendet die App trotzdem.
    pub async fn materialize_on_exit(self: &Arc<Self>) {
        if self.exiting.swap(true, Ordering::SeqCst) || !self.has_stealth() {
            return;
        }
        let Some(st) = self.app_state() else { return };
        let _ = tokio::time::timeout(EXIT_BUDGET, self.materialize_all(&st, "App beendet")).await;
    }

    pub fn exit_ready(&self) -> bool {
        self.exiting.load(Ordering::SeqCst) || !self.has_stealth()
    }

    /// Vor dem Ruhezustand, aufgerufen vom Power-Thread.
    pub async fn materialize_before_sleep(self: &Arc<Self>) {
        if !self.has_stealth() {
            return;
        }
        let Some(st) = self.app_state() else { return };
        let _ = tokio::time::timeout(EXIT_BUDGET, self.materialize_all(&st, "Ruhezustand")).await;
    }
}

pub(crate) fn materialize_due(outage_ms: i64, after_secs: u32) -> bool {
    outage_ms > i64::from(after_secs) * 1000
}
