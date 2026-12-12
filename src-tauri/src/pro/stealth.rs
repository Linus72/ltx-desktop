use super::{plan, protect, push_log, ProEngine};
use crate::core::Core;
use crate::error::AppError;
use crate::exchange::StreamEvent;
use crate::market::universe::now_ms;
use crate::state::AppState;
use crate::trading::exec::{self, Env};
use crate::types::{MarketCtx, NoticeLevel, OrderStatusView, PlanState, PositionPlan, StopMode, TriggerSource};
use rust_decimal::Decimal;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

const REST_EVERY_MS: i64 = 3_000;
const REST_MAX_AGE_MS: i64 = 10_000;
const EXIT_TRIES: usize = 4;
const DISCONNECT_ALARM_MS: i64 = 5_000;

#[derive(Clone, Copy)]
pub struct RestPx {
    pub mark: Option<Decimal>,
    pub mid: Option<Decimal>,
}

#[derive(Default)]
pub struct Prices {
    pub last: HashMap<String, Decimal>,
    pub rest: HashMap<String, (RestPx, i64)>,
    pub rest_at: i64,
    pub trades: HashMap<String, tokio::task::JoinHandle<()>>,
    pub alarmed: bool,
}

impl Prices {
    pub fn reset(&mut self) {
        for (_, t) in self.trades.drain() {
            t.abort();
        }
        self.last.clear();
        self.rest.clear();
        self.rest_at = 0;
        self.alarmed = false;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Link {
    Up,
    WentDown,
    Down(i64),
    Back(i64),
}

pub(crate) fn link(connected: bool, down_since: Option<i64>, now: i64) -> Link {
    match (connected, down_since) {
        (false, None) => Link::WentDown,
        (false, Some(t)) => Link::Down(now - t),
        (true, Some(t)) => Link::Back(now - t),
        (true, None) => Link::Up,
    }
}

pub(crate) fn fresh(at: i64, now: i64) -> bool {
    now - at <= REST_MAX_AGE_MS
}

pub(crate) fn rest_px(r: RestPx, source: TriggerSource) -> Option<Decimal> {
    match source {
        TriggerSource::Mark => r.mark.or(r.mid),
        TriggerSource::Mid | TriggerSource::Last => r.mid.or(r.mark),
    }
}

fn source_name(s: TriggerSource) -> &'static str {
    match s {
        TriggerSource::Mark => "Mark",
        TriggerSource::Mid => "Mid",
        TriggerSource::Last => "Last",
    }
}

impl ProEngine {
    pub(crate) async fn stealth_tick(self: &Arc<Self>) {
        let Some(st) = self.app_state() else { return };
        if self.scope().is_none() {
            return;
        }
        let core = st.core();
        let now = now_ms();
        let plans: Vec<PositionPlan> =
            self.open_plans().into_iter().filter(|p| p.mode == StopMode::Stealth && p.state == PlanState::Active).collect();
        self.sync_trades(&core, &plans);
        let connected = core.hl.ws.is_connected();
        let down = *self.ws_down_since.lock();
        match link(connected, down, now) {
            Link::WentDown => {
                *self.ws_down_since.lock() = Some(now);
                self.prices.lock().rest.clear();
                self.emit();
            }
            Link::Down(ms) => self.disconnect_alarm(&st, ms),
            Link::Back(ms) => {
                *self.ws_down_since.lock() = None;
                self.prices.lock().alarmed = false;
                self.refresh_rest(&core, &plans).await;
                self.check_plans(&st, &core, &plans, true).await;
                self.on_reconnected(&st, ms).await;
                self.emit();
                return;
            }
            Link::Up => {}
        }
        if connected {
            self.check_plans(&st, &core, &plans, false).await;
            return;
        }
        if now - self.prices.lock().rest_at >= REST_EVERY_MS {
            self.refresh_rest(&core, &plans).await;
        }
        self.check_plans(&st, &core, &plans, true).await;
    }

    fn disconnect_alarm(&self, st: &AppState, down_ms: i64) {
        if down_ms < DISCONNECT_ALARM_MS || !st.settings().pro.disconnect_alarm {
            return;
        }
        let open = st.accounts.snapshot.read().positions.len();
        if open == 0 {
            return;
        }
        {
            let mut p = self.prices.lock();
            if p.alarmed {
                return;
            }
            p.alarmed = true;
        }
        let body = format!("{open} offene Position(en). LTX prüft Stealth-Stops per REST weiter, an der Börse liegen die Notfall-Stops.");
        self.alarm("Verbindung unterbrochen", &body);
        self.remote(crate::remote::AlarmKind::Disconnect, "Verbindung zu Hyperliquid unterbrochen", &body);
    }

    fn sync_trades(self: &Arc<Self>, core: &Arc<Core>, plans: &[PositionPlan]) {
        let want: HashSet<String> = plans.iter().filter(|p| p.source == TriggerSource::Last).map(|p| p.coin.clone()).collect();
        let mut pr = self.prices.lock();
        let drop: Vec<String> = pr.trades.keys().filter(|c| !want.contains(*c)).cloned().collect();
        for c in drop {
            if let Some(t) = pr.trades.remove(&c) {
                t.abort();
            }
            pr.last.remove(&c);
        }
        for coin in want {
            if pr.trades.contains_key(&coin) {
                continue;
            }
            let mut rx = core.ex.trade_stream(&coin);
            let me = self.clone();
            let c = coin.clone();
            let task = tokio::spawn(async move {
                while let Some(ev) = rx.recv().await {
                    if let StreamEvent::Data(v) = ev {
                        if let Some(t) = v.iter().max_by_key(|t| t.time) {
                            me.prices.lock().last.insert(c.clone(), t.px);
                        }
                    }
                }
            });
            pr.trades.insert(coin, task);
        }
    }

    async fn refresh_rest(&self, core: &Arc<Core>, plans: &[PositionPlan]) {
        self.prices.lock().rest_at = now_ms();
        let mut by_dex: HashMap<String, Vec<&PositionPlan>> = HashMap::new();
        for p in plans {
            if let Some(m) = core.universe.market(&p.market_id) {
                by_dex.entry(m.dex.clone()).or_default().push(p);
            }
        }
        for (dex, list) in by_dex {
            let v = match core.hl.info.post(json!({ "type": "metaAndAssetCtxs", "dex": dex }), 0).await {
                Ok(v) => v,
                Err(e) => {
                    tracing::warn!(%e, dex, "REST-Preise nicht geladen");
                    continue;
                }
            };
            let names: Vec<String> = v
                .get(0)
                .and_then(|m| m.get("universe"))
                .and_then(|u| u.as_array())
                .map(|a| a.iter().map(|x| x.get("name").and_then(|n| n.as_str()).unwrap_or_default().to_string()).collect())
                .unwrap_or_default();
            let ctxs = v.get(1).and_then(|c| c.as_array()).cloned().unwrap_or_default();
            let mut live = Vec::new();
            {
                let mut pr = self.prices.lock();
                for p in list {
                    let Some(i) = names.iter().position(|n| *n == p.coin) else { continue };
                    let Some(raw) = ctxs.get(i) else { continue };
                    let mut c = MarketCtx::default();
                    crate::hl::streams::merge_ctx(&mut c, raw);
                    pr.rest.insert(p.coin.clone(), (RestPx { mark: c.mark_px, mid: c.mid_px }, now_ms()));
                    if c.mark_px.is_some() {
                        let mut cur = core.universe.ctx(&p.market_id).unwrap_or_default();
                        crate::hl::streams::merge_ctx(&mut cur, raw);
                        live.push((p.coin.clone(), cur));
                    }
                }
            }
            core.universe.apply_ctxs(live);
        }
    }

    pub(crate) fn price(&self, st: &AppState, core: &Core, p: &PositionPlan, rest: bool) -> Option<Decimal> {
        if rest {
            let (r, at) = *self.prices.lock().rest.get(&p.coin)?;
            return fresh(at, now_ms()).then(|| rest_px(r, p.source)).flatten();
        }
        let ctx = core.universe.ctx(&p.market_id);
        match p.source {
            TriggerSource::Mark => ctx.and_then(|c| c.mark_px),
            TriggerSource::Mid => protect::book(st, &p.market_id).and_then(|b| b.mid()).or_else(|| ctx.and_then(|c| c.mid_px)),
            TriggerSource::Last => self.prices.lock().last.get(&p.coin).copied().or_else(|| ctx.and_then(|c| c.mark_px)),
        }
    }

    async fn check_plans(self: &Arc<Self>, st: &AppState, core: &Arc<Core>, plans: &[PositionPlan], rest: bool) {
        for p in plans {
            let Some(px) = self.price(st, core, p, rest) else { continue };
            if plan::stop_hit(p.is_long, p.stop, px) {
                self.fire(st, core, p, px, "Lokaler Stop", rest).await;
            } else if p.take_profit.map(|t| plan::target_hit(p.is_long, t, px)).unwrap_or(false) {
                self.fire(st, core, p, px, "Lokales Ziel", rest).await;
            }
        }
    }

    /// Schließt die Position reduce-only per IOC, bis zu vier Versuche mit frischem Referenzpreis.
    pub(crate) async fn fire(self: &Arc<Self>, st: &AppState, core: &Arc<Core>, p: &PositionPlan, px: Decimal, what: &str, rest: bool) {
        let Some(_busy) = self.busy_begin(p.id) else { return };
        let text = format!("{what} ausgelöst @ {px} ({})", source_name(p.source));
        self.update_plan(p.id, |x| {
            x.state = PlanState::Triggered;
            push_log(x, "trigger", &text);
        });
        self.journal_note(&p.coin, &text);
        if what.contains("Stop") {
            self.remote(crate::remote::AlarmKind::Stop, &format!("{what} ausgelöst"), &format!("{} {}: {text}", p.coin, if p.is_long { "Long" } else { "Short" }));
        }
        let size = st.accounts.snapshot.read().positions.iter().find(|x| x.coin == p.coin && x.is_long == p.is_long).map(|x| x.size);
        let Some(mut remaining) = size else { return };
        let settings = st.settings();
        let mut last = String::new();
        let mut done = false;
        for i in 0..EXIT_TRIES {
            let reference = if i == 0 { px } else { self.price(st, core, p, rest).unwrap_or(px) };
            let b = protect::book(st, &p.market_id);
            let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: b.as_ref() };
            match exec::exit_ioc(&env, &p.market_id, Some(remaining), reference, p.slippage_pct).await {
                Ok(r) if r.ok => {
                    let filled: Decimal = r
                        .statuses
                        .iter()
                        .map(|s| match s {
                            OrderStatusView::Filled { total_sz, .. } => *total_sz,
                            _ => Decimal::ZERO,
                        })
                        .sum();
                    remaining -= filled;
                    if remaining <= Decimal::ZERO {
                        done = true;
                        break;
                    }
                    last = format!("Rest {remaining} nicht gefüllt");
                }
                Ok(r) => last = r.message,
                Err(AppError::Invalid(m)) if exec::no_position(&m) => {
                    done = true;
                    break;
                }
                Err(e) => last = e.to_string(),
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        self.placed.lock().insert(p.id, now_ms());
        if done {
            if let Some(oid) = p.emergency_oid {
                let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: None };
                if let Err(e) = exec::cancel(&env, &[oid]).await {
                    tracing::debug!(%e, "Notfall-Stop nicht storniert");
                }
            }
            self.update_plan(p.id, |x| push_log(x, "exit", "Position lokal geschlossen"));
            self.notify(NoticeLevel::Info, what, &format!("{}: Position geschlossen", p.coin));
        } else {
            let msg = format!("{}: {what} nicht vollständig ausgeführt ({last}). Der Notfall-Stop an der Börse bleibt aktiv.", p.coin);
            self.update_plan(p.id, |x| push_log(x, "exit", &msg));
            self.journal_note(&p.coin, &msg);
            self.alarm("Stealth-Stop unvollständig", &msg);
        }
    }
}
