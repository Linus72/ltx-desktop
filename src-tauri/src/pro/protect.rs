use super::{get, plan, push_log, ProEngine};
use crate::error::{AppError, Result};
use crate::market::book::OrderBook;
use crate::market::universe::now_ms;
use crate::state::AppState;
use crate::trading::exec::{self, Env};
use crate::trading::risk::Emergency;
use crate::trading::rules::Intent;
use crate::types::{
    AccountSnapshot, Market, MarketKind, OrderDraft, OrderKind, OrderPreview, OrderResult, OrderStatusView, PlanState, PlanTarget,
    PositionPlan, StopMode,
};
use rust_decimal::Decimal;
use std::sync::Arc;

const PLACE_GRACE_MS: i64 = 10_000;
const MAX_ATTEMPTS: u32 = 2;
const POSITION_WAIT_STEPS: u32 = 30;

pub fn book(st: &AppState, market_id: &str) -> Option<OrderBook> {
    st.feed_for(market_id).map(|f| f.book.read().clone()).filter(|b| b.ready)
}

pub async fn after_place(
    env: &Env<'_>,
    m: &Market,
    d: &OrderDraft,
    p: &OrderPreview,
    it: &Intent,
    emergency: Option<&Emergency>,
    r: &OrderResult,
) {
    let Some(e) = get() else { return };
    if !r.ok || m.kind != MarketKind::Perp || it.reduce_only || d.kind == OrderKind::Twap {
        return;
    }
    let Some(stop) = it.stop else { return };
    let targets: Vec<PlanTarget> = d
        .targets
        .iter()
        .flatten()
        .take(3)
        .map(|t| PlanTarget {
            px: crate::market::rounding::round_px(m, t.px, rust_decimal::RoundingStrategy::MidpointNearestEven),
            pct: t.pct,
            done: false,
            oid: None,
        })
        .collect();
    let filled = r.statuses.iter().find_map(|s| match s {
        OrderStatusView::Filled { total_sz, avg_px, .. } if !total_sz.is_zero() => Some((*total_sz, *avg_px)),
        _ => None,
    });
    let id = match e.plan_for(&m.coin).filter(|pl| pl.is_long == it.is_buy) {
        Some(pl) => {
            e.update_plan(pl.id, |x| push_log(x, "entry", "Position vergrößert"));
            pl.id
        }
        None => {
            let Some((net, account)) = e.scope() else { return };
            let plan = PositionPlan {
                net,
                account,
                market_id: m.id.clone(),
                coin: m.coin.clone(),
                is_long: it.is_buy,
                mode: p.stop_mode,
                source: env.settings.pro.trigger_source,
                slippage_pct: env.settings.pro.stealth_slippage_pct,
                entry: Some(it.entry),
                size: it.size,
                initial_size: it.size,
                initial_stop: stop,
                stop,
                take_profit: if targets.is_empty() { p.tp.or(d.tp) } else { None },
                targets: targets.clone(),
                emergency: emergency.map(|x| x.px),
                auto: d.auto.as_ref().map(|a| a.fresh()),
                ..Default::default()
            };
            match e.add_plan(plan) {
                Ok(pl) => {
                    let mut rules = Vec::new();
                    if let Some(a) = &pl.auto {
                        if a.breakeven {
                            rules.push(format!("Einstand bei {} R", a.be_at_r));
                        }
                        if !a.partials.is_empty() {
                            rules.push(format!("{} Teilverkäufe", a.partials.len()));
                        }
                        if a.trail != crate::types::TrailKind::Off {
                            rules.push("Trailing".into());
                        }
                        if let Some(min) = a.time_stop_min {
                            rules.push(format!("Zeit-Stop {min} min"));
                        }
                    }
                    if !pl.targets.is_empty() {
                        rules.push(format!("{} Ziele", pl.targets.len()));
                    }
                    let mode = if pl.mode == StopMode::Stealth { "Stealth-Stop" } else { "Stop an der Börse" };
                    let text = if rules.is_empty() {
                        format!("Plan: {mode} @ {}", pl.stop)
                    } else {
                        format!("Plan: {mode} @ {}, {}", pl.stop, rules.join(", "))
                    };
                    e.journal_note(&pl.coin, &text);
                    pl.id
                }
                Err(err) => {
                    tracing::warn!(%err, "Positionsplan nicht gespeichert");
                    e.alarm("Plan nicht gespeichert", &format!("{}: Positionsplan konnte nicht gespeichert werden", m.coin));
                    return;
                }
            }
        }
    };
    let Some((sz, px)) = filled else { return };
    e.placed.lock().insert(id, now_ms());
    let mode = e.update_plan(id, |pl| {
        if pl.state == PlanState::Pending {
            pl.state = PlanState::Active;
            pl.entry = Some(px);
            pl.size = sz;
            pl.initial_size = pl.initial_size.max(sz);
            push_log(pl, "entry", &format!("Ausgeführt: {sz} @ {px}"));
        }
        pl.mode
    });
    if mode == Some(StopMode::Stealth) {
        e.secure(env, id).await;
    }
}

impl ProEngine {
    pub async fn adopt(self: &Arc<Self>, env: &Env<'_>, market_id: &str, is_long: bool, stop: Decimal, mode: StopMode, origin: &str) -> Option<(i64, bool)> {
        let m = env.uni.market(market_id)?;
        if m.kind != MarketKind::Perp {
            return None;
        }
        if let Some(pl) = self.plan_for(&m.coin).filter(|p| p.is_long == is_long) {
            return Some((pl.id, false));
        }
        let pos = env.acc.snapshot.read().positions.iter().find(|p| p.market_id == m.id && p.is_long == is_long).cloned()?;
        let (net, account) = self.scope()?;
        let plan = PositionPlan {
            net,
            account,
            market_id: m.id.clone(),
            coin: m.coin.clone(),
            is_long,
            mode,
            source: env.settings.pro.trigger_source,
            slippage_pct: env.settings.pro.stealth_slippage_pct,
            entry: pos.entry_px,
            size: pos.size,
            initial_size: pos.size,
            initial_stop: stop,
            stop,
            state: PlanState::Active,
            ..Default::default()
        };
        match self.add_plan(plan) {
            Ok(pl) => {
                let kind = if mode == StopMode::Stealth { "Stealth-Stop" } else { "Stop an der Börse" };
                self.journal_note(&pl.coin, &format!("Plan ({origin}): {kind} @ {stop}"));
                self.secure(env, pl.id).await;
                Some((pl.id, true))
            }
            Err(err) => {
                tracing::warn!(%err, "Positionsplan nicht gespeichert");
                self.alarm("Plan nicht gespeichert", &format!("{}: Positionsplan konnte nicht gespeichert werden", m.coin));
                None
            }
        }
    }

    pub async fn reprotect(self: &Arc<Self>, env: &Env<'_>, id: i64) -> Result<()> {
        let Some(pl) = self.plans.read().iter().find(|p| p.id == id).cloned() else { return Ok(()) };
        let old = match pl.mode {
            StopMode::Stealth => pl.emergency_oid,
            StopMode::Exchange => pl.stop_oid,
        };
        let Some(_busy) = self.busy_begin(id) else {
            return Err(AppError::Invalid(format!("{}: Plan wird gerade bearbeitet", pl.coin)));
        };
        self.place_protection(env, id).await?;
        if let Some(o) = old {
            self.orphans.lock().push(o);
        }
        Ok(())
    }

    pub(crate) fn busy_begin(&self, id: i64) -> Option<Busy<'_>> {
        self.busy.lock().insert(id).then_some(Busy { e: self, id })
    }

    /// Setzt den Börsen-Stop eines Plans (Notfall-Stop im Stealth-Modus), zwei Versuche, sonst schließen.
    pub async fn secure(self: &Arc<Self>, env: &Env<'_>, id: i64) {
        let Some(_busy) = self.busy_begin(id) else { return };
        let Some(market_id) = self.plans.read().iter().find(|p| p.id == id).map(|p| p.market_id.clone()) else { return };
        for _ in 0..POSITION_WAIT_STEPS {
            if env.acc.snapshot.read().positions.iter().any(|x| x.market_id == market_id) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        let mut last = String::new();
        let mut unseen = false;
        for _ in 0..MAX_ATTEMPTS {
            match self.place_protection(env, id).await {
                Ok(()) => return,
                Err(err) => {
                    unseen = matches!(&err, AppError::Invalid(m) if exec::no_position(m));
                    last = err.to_string();
                    tracing::warn!(id, %last, "Schutz-Stop fehlgeschlagen");
                    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
                }
            }
        }
        if unseen {
            self.update_plan(id, |x| push_log(x, "protect", "Position noch nicht sichtbar, der Schutzwächter setzt den Stop"));
            return;
        }
        self.fail_safe(env, id, &last).await;
    }

    async fn place_protection(&self, env: &Env<'_>, id: i64) -> Result<()> {
        let pl = self.plans.read().iter().find(|p| p.id == id).cloned().ok_or_else(|| AppError::Invalid("Plan fehlt".into()))?;
        let px = match pl.mode {
            StopMode::Stealth => pl
                .emergency
                .or_else(|| plan::emergency_px(pl.is_long, pl.entry?, pl.initial_stop, env.settings.pro.emergency_factor))
                .ok_or_else(|| AppError::Invalid("Notfall-Stop fehlt".into()))?,
            StopMode::Exchange => pl.stop,
        };
        let r = exec::place_stop(env, &pl.market_id, px).await?;
        if !r.ok {
            return Err(AppError::Invalid(r.message));
        }
        let oid = exec::first_oid(&r);
        self.placed.lock().insert(id, now_ms());
        self.update_plan(id, |x| match x.mode {
            StopMode::Stealth => {
                x.emergency = Some(px);
                x.emergency_oid = oid;
                if x.emergency_gap.is_none() {
                    x.emergency_gap = Some((x.stop - px).abs());
                }
                push_log(x, "emergency", &format!("Notfall-Stop an der Börse @ {px}"));
            }
            StopMode::Exchange => {
                x.stop_oid = oid;
                push_log(x, "stop", &format!("Stop an der Börse @ {px}"));
            }
        });
        Ok(())
    }

    async fn fail_safe(&self, env: &Env<'_>, id: i64, why: &str) {
        let Some(pl) = self.plans.read().iter().find(|p| p.id == id).cloned() else { return };
        let closed = exec::close_position(env, &pl.market_id, Decimal::ONE_HUNDRED, None).await;
        let text = match &closed {
            Ok(r) if r.ok => format!("Stop ließ sich nicht setzen ({why}). Position geschlossen."),
            Ok(r) => format!("Stop ließ sich nicht setzen ({why}). Schließen fehlgeschlagen: {}", r.message),
            Err(e) => format!("Stop ließ sich nicht setzen ({why}). Schließen fehlgeschlagen: {e}"),
        };
        self.update_plan(id, |x| push_log(x, "failsafe", &text));
        self.journal_note(&pl.coin, &text);
        self.alarm("Position ungeschützt", &format!("{}: {text}", pl.coin));
    }

    /// Schutzwächter: fehlende Börsen-Stops nachsetzen.
    pub(crate) async fn watch_protection(self: &Arc<Self>, st: &AppState, snap: &AccountSnapshot) {
        let core = st.core();
        if !core.hl.ws.is_connected() {
            return;
        }
        let now = now_ms();
        let plans = self.open_plans();
        for pl in plans.iter().filter(|p| matches!(p.state, PlanState::Active | PlanState::Triggered)) {
            if !snap.positions.iter().any(|x| x.coin == pl.coin && x.is_long == pl.is_long) {
                continue;
            }
            let stops: Vec<u64> = plan::closing_stops(&snap.open_orders, &pl.coin, pl.is_long).map(|o| o.oid).collect();
            if !stops.is_empty() {
                let known = |o: Option<u64>| o.map(|o| stops.contains(&o)).unwrap_or(false);
                let fix = match pl.mode {
                    StopMode::Stealth if !known(pl.emergency_oid) => Some(stops[0]),
                    StopMode::Exchange if !known(pl.stop_oid) => Some(stops[0]),
                    _ => None,
                };
                if let Some(oid) = fix {
                    self.update_plan(pl.id, |x| match x.mode {
                        StopMode::Stealth => x.emergency_oid = Some(oid),
                        StopMode::Exchange => x.stop_oid = Some(oid),
                    });
                }
                continue;
            }
            if self.placed.lock().get(&pl.id).map(|t| now - t < PLACE_GRACE_MS).unwrap_or(false) {
                continue;
            }
            let settings = st.settings();
            let b = book(st, &pl.market_id);
            let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: b.as_ref() };
            self.update_plan(pl.id, |x| push_log(x, "guard", "Börsen-Stop fehlt, wird nachgesetzt"));
            self.secure(&env, pl.id).await;
        }
    }

    pub fn on_stop_set(&self, coin: &str, sl: Option<Decimal>) {
        let Some(pl) = self.plan_for(coin) else { return };
        self.update_plan(pl.id, |x| match sl {
            Some(s) => {
                x.mode = StopMode::Exchange;
                x.stop = s;
                x.stop_oid = None;
                x.emergency_oid = None;
                push_log(x, "stop", &format!("Stop an der Börse gesetzt @ {s}"));
            }
            None => {
                x.state = PlanState::Closed;
                push_log(x, "stop", "Stop entfernt, Plan beendet");
            }
        });
    }

    pub fn on_stop_moved(&self, coin: &str, oid: u64, px: Decimal) {
        let Some(pl) = self.plan_for(coin) else { return };
        self.update_plan(pl.id, |x| {
            if x.emergency_oid == Some(oid) {
                x.emergency = Some(px);
                push_log(x, "emergency", &format!("Notfall-Stop verschoben @ {px}"));
            } else if x.mode == StopMode::Exchange {
                x.stop = px;
                x.stop_oid = Some(oid);
                push_log(x, "stop", &format!("Stop verschoben @ {px}"));
            }
        });
    }
}

pub(crate) struct Busy<'a> {
    e: &'a ProEngine,
    id: i64,
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.e.busy.lock().remove(&self.id);
    }
}
