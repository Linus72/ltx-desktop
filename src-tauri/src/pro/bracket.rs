use super::{plan, protect, ProEngine};
use crate::market::rounding::round_sz;
use crate::market::universe::now_ms;
use crate::state::AppState;
use crate::trading::exec::{self, Env};
use crate::types::{AccountSnapshot, OpenOrder, PlanState, PositionPlan, StopMode};
use rust_decimal::Decimal;
use std::collections::HashSet;
use std::sync::Arc;

const GRACE_MS: i64 = 10_000;

impl ProEngine {
    pub(crate) async fn run_targets(self: &Arc<Self>, st: &AppState, snap: &AccountSnapshot) {
        let core = st.core();
        if !core.hl.ws.is_connected() {
            return;
        }
        let settings = st.settings();
        let now = now_ms();
        let plans: Vec<PositionPlan> =
            self.open_plans().into_iter().filter(|p| p.state == PlanState::Active && p.targets.iter().any(|t| !t.done)).collect();
        for pl in plans {
            let Some(pos) = snap.positions.iter().find(|x| x.coin == pl.coin && x.is_long == pl.is_long) else { continue };
            if self.busy.lock().contains(&pl.id) {
                continue;
            }
            let Some(m) = core.universe.market(&pl.market_id) else { continue };
            let b = protect::book(st, &pl.market_id);
            let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: b.as_ref() };
            let mut ts = pl.targets.clone();
            let mut changed = false;
            let fresh = self.placed.lock().get(&pl.id).map(|t| now - t < GRACE_MS).unwrap_or(false);
            match pl.mode {
                StopMode::Stealth => {
                    let Some(px) = self.price(st, &core, &pl, false) else { continue };
                    let mut left = pos.size;
                    for (i, t) in ts.iter_mut().enumerate() {
                        if t.done || left.is_zero() || !plan::target_hit(pl.is_long, t.px, px) {
                            continue;
                        }
                        t.done = true;
                        changed = true;
                        let sz = round_sz(&m, pl.initial_size * t.pct / Decimal::ONE_HUNDRED).min(left);
                        let text = format!("Ziel {} erreicht: {} % @ {}", i + 1, t.pct, t.px);
                        match exec::exit_ioc(&env, &pl.market_id, Some(sz), px, pl.slippage_pct).await {
                            Ok(r) if r.ok => {
                                left -= sz;
                                self.record(&pl, "target", &text);
                            }
                            Ok(r) => self.record(&pl, "target", &format!("{text}, Ausführung fehlgeschlagen: {}", r.message)),
                            Err(e) => self.record(&pl, "target", &format!("{text}, Ausführung fehlgeschlagen: {e}")),
                        }
                    }
                }
                StopMode::Exchange => {
                    let open: HashSet<u64> = snap.open_orders.iter().map(|o| o.oid).collect();
                    if !fresh {
                        for (i, t) in ts.iter_mut().enumerate() {
                            let Some(oid) = t.oid else { continue };
                            if t.done || open.contains(&oid) {
                                continue;
                            }
                            t.done = true;
                            changed = true;
                            let filled = snap.fills.iter().any(|f| f.oid == oid);
                            let text = if filled {
                                format!("Ziel {} gefüllt: {} % @ {}", i + 1, t.pct, t.px)
                            } else {
                                format!("Ziel {} nicht mehr im Buch", i + 1)
                            };
                            self.record(&pl, "target", &text);
                        }
                    }
                    for (i, t) in ts.iter_mut().enumerate() {
                        if t.done || t.oid.is_some() {
                            continue;
                        }
                        let sz = pl.initial_size * t.pct / Decimal::ONE_HUNDRED;
                        match exec::place_target(&env, &pl.market_id, t.px, sz).await {
                            Ok(r) if r.ok => {
                                t.oid = exec::first_oid(&r);
                                self.placed.lock().insert(pl.id, now);
                                self.record(&pl, "target", &format!("Ziel {} an der Börse: {} % @ {}", i + 1, t.pct, t.px));
                            }
                            Ok(r) => {
                                t.done = true;
                                self.record(&pl, "target", &format!("Ziel {} nicht platziert: {}", i + 1, r.message));
                            }
                            Err(e) => {
                                t.done = true;
                                self.record(&pl, "target", &format!("Ziel {} nicht platziert: {e}", i + 1));
                            }
                        }
                        changed = true;
                    }
                    if !fresh {
                        let resting: Vec<OpenOrder> = ts
                            .iter()
                            .filter(|t| !t.done)
                            .filter_map(|t| t.oid)
                            .filter_map(|oid| snap.open_orders.iter().find(|o| o.oid == oid).cloned())
                            .collect();
                        self.fit_targets(&env, &pl, &resting, pos.size).await;
                    }
                }
            }
            if changed {
                self.update_plan(pl.id, |x| x.targets = ts);
            }
        }
    }

    /// Übrige Ziele an die Restgröße anpassen, von hinten nach vorn.
    async fn fit_targets(&self, env: &Env<'_>, pl: &PositionPlan, resting: &[OpenOrder], size: Decimal) {
        let total: Decimal = resting.iter().map(|o| o.sz).sum();
        let mut excess = total - size;
        if excess <= Decimal::ZERO {
            return;
        }
        let Some(m) = env.uni.market(&pl.market_id) else { return };
        for o in resting.iter().rev() {
            if excess <= Decimal::ZERO {
                break;
            }
            let next = round_sz(&m, (o.sz - excess).max(Decimal::ZERO));
            let res = if next.is_zero() {
                exec::cancel(env, &[o.oid]).await
            } else {
                exec::modify(env, o.oid, None, None, Some(next)).await
            };
            excess -= o.sz - next;
            match res {
                Ok(r) if r.ok => self.record(pl, "target", &format!("Ziel an Restgröße angepasst: {} → {next}", o.sz)),
                Ok(r) => tracing::warn!(msg = %r.message, "Ziel nicht angepasst"),
                Err(e) => tracing::warn!(%e, "Ziel nicht angepasst"),
            }
        }
    }

    pub(crate) async fn cancel_orphans(&self, st: &AppState, snap: &AccountSnapshot) {
        let list: Vec<u64> = std::mem::take(&mut *self.orphans.lock());
        let open: Vec<u64> = list.into_iter().filter(|o| snap.open_orders.iter().any(|x| x.oid == *o)).collect();
        if open.is_empty() {
            return;
        }
        let core = st.core();
        let settings = st.settings();
        let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: None };
        match exec::cancel(&env, &open).await {
            Ok(r) => tracing::info!(n = open.len(), ok = r.ok, "Gegenstücke geschlossener Position storniert"),
            Err(e) => tracing::warn!(%e, "Gegenstücke nicht storniert"),
        }
    }
}
