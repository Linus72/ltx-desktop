//! Pro-Erweiterung: Positionspläne mit Stealth-Stops, Notfall-Stops und Schutzwächter.
pub mod auto;
pub mod bracket;
pub mod materialize;
pub mod plan;
pub mod protect;
pub mod stealth;
pub mod store;

use crate::db::Db;
use crate::error::Result;
use crate::hub::Hub;
use crate::market::universe::now_ms;
use crate::network::Network;
use crate::state::AppState;
use crate::types::{
    AccountSnapshot, AppEvent, Notice, NoticeLevel, PlanEvent, PlanState, PositionPlan, ProState, ProtectionRow, StopMode,
};
use parking_lot::{Mutex, RwLock};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Manager};

static ENGINE: OnceLock<Arc<ProEngine>> = OnceLock::new();

type CandleCache = HashMap<(String, String), (i64, Vec<crate::types::Candle>)>;

pub fn init(db: Arc<Db>, hub: Arc<Hub>) -> Arc<ProEngine> {
    ENGINE.get_or_init(|| Arc::new(ProEngine::new(db, hub))).clone()
}

pub fn get() -> Option<Arc<ProEngine>> {
    ENGINE.get().cloned()
}

const PENDING_GRACE_MS: i64 = 15_000;
const LOG_MAX: usize = 200;
const EMERGENCY_MEMORY_MS: i64 = 600_000;

pub struct ProEngine {
    pub(crate) db: Arc<Db>,
    pub(crate) hub: Arc<Hub>,
    app: OnceLock<AppHandle>,
    scope: Mutex<Option<(Network, String)>>,
    pub(crate) plans: RwLock<Vec<PositionPlan>>,
    protection: RwLock<Vec<ProtectionRow>>,
    reported: Mutex<HashSet<String>>,
    last_emit: Mutex<String>,
    pub(crate) ws_down_since: Mutex<Option<i64>>,
    pub(crate) awake: AtomicBool,
    pub(crate) busy: Mutex<HashSet<i64>>,
    pub(crate) placed: Mutex<HashMap<i64, i64>>,
    pub(crate) prices: Mutex<stealth::Prices>,
    pub(crate) exiting: AtomicBool,
    pub(crate) candles: Mutex<CandleCache>,
    pub(crate) orphans: Mutex<Vec<u64>>,
    closed_emergency: Mutex<HashMap<u64, i64>>,
}

impl ProEngine {
    pub fn new(db: Arc<Db>, hub: Arc<Hub>) -> Self {
        Self {
            db,
            hub,
            app: OnceLock::new(),
            scope: Mutex::new(None),
            plans: RwLock::new(Vec::new()),
            protection: RwLock::new(Vec::new()),
            reported: Mutex::new(HashSet::new()),
            last_emit: Mutex::new(String::new()),
            ws_down_since: Mutex::new(None),
            awake: AtomicBool::new(false),
            busy: Mutex::new(HashSet::new()),
            placed: Mutex::new(HashMap::new()),
            prices: Mutex::new(stealth::Prices::default()),
            exiting: AtomicBool::new(false),
            candles: Mutex::new(HashMap::new()),
            closed_emergency: Mutex::new(HashMap::new()),
            orphans: Mutex::new(Vec::new()),
        }
    }

    pub fn app(&self) -> Option<&AppHandle> {
        self.app.get()
    }

    pub(crate) fn app_state(&self) -> Option<tauri::State<'_, AppState>> {
        self.app.get()?.try_state::<AppState>()
    }

    pub fn start(self: &Arc<Self>, app: AppHandle) {
        let _ = self.app.set(app);
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut t = tokio::time::interval(Duration::from_secs(1));
            t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                t.tick().await;
                me.tick().await;
            }
        });
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut t = tokio::time::interval(Duration::from_millis(250));
            t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                t.tick().await;
                me.stealth_tick().await;
            }
        });
    }

    pub fn scope(&self) -> Option<(Network, String)> {
        self.scope.lock().clone()
    }

    async fn tick(self: &Arc<Self>) {
        let Some(st) = self.app_state() else { return };
        let net = st.core().net;
        let user = st.accounts.active().map(|a| a.user.to_lowercase());
        self.ensure_scope(user.map(|u| (net, u)));
        let snap = {
            let s = st.accounts.snapshot.read();
            let ready = !s.loading && s.active.as_ref().map(|a| Some(a.user.to_lowercase()) == self.scope().map(|x| x.1)).unwrap_or(false);
            if !ready {
                drop(s);
                self.emit();
                return;
            }
            s.clone()
        };
        self.sync(&snap);
        self.watch_protection(&st, &snap).await;
        self.run_automations(&st, &snap).await;
        self.run_targets(&st, &snap).await;
        self.cancel_orphans(&st, &snap).await;
        let need = st.settings().pro.keep_awake && (!snap.positions.is_empty() || !self.plans.read().is_empty() || self.local_orders() > 0);
        self.awake.store(crate::power::keep_awake(need), Ordering::Relaxed);
        self.emit();
    }

    pub fn local_orders(&self) -> usize {
        crate::algo::get().map(|a| a.running()).unwrap_or(0)
    }

    fn ensure_scope(&self, next: Option<(Network, String)>) {
        let mut cur = self.scope.lock();
        if *cur == next {
            return;
        }
        *cur = next.clone();
        let plans = match &next {
            Some((net, acc)) => store::load_open(&self.db, *net, acc),
            None => vec![],
        };
        tracing::info!(count = plans.len(), "Positionspläne geladen");
        *self.plans.write() = plans;
        self.reported.lock().clear();
        self.protection.write().clear();
        self.prices.lock().reset();
        self.placed.lock().clear();
    }

    pub fn add_plan(&self, mut plan: PositionPlan) -> Result<PositionPlan> {
        let now = now_ms();
        plan.created_at = now;
        plan.updated_at = now;
        push_log(&mut plan, "plan", "Plan angelegt");
        store::insert(&self.db, &mut plan)?;
        let mut plans = self.plans.write();
        if let Some(old) = plans.iter_mut().find(|p| p.coin == plan.coin && p.state != PlanState::Closed) {
            old.state = PlanState::Closed;
            old.updated_at = now;
            push_log(old, "plan", "Durch neuen Plan ersetzt");
            let _ = store::save(&self.db, old);
        }
        plans.retain(|p| p.state != PlanState::Closed);
        plans.push(plan.clone());
        drop(plans);
        self.emit();
        Ok(plan)
    }

    /// Ändert einen Plan im Speicher und in SQLite.
    pub fn update_plan<R>(&self, id: i64, f: impl FnOnce(&mut PositionPlan) -> R) -> Option<R> {
        let mut plans = self.plans.write();
        let p = plans.iter_mut().find(|p| p.id == id)?;
        let r = f(p);
        p.updated_at = now_ms();
        if p.log.len() > LOG_MAX {
            let cut = p.log.len() - LOG_MAX;
            p.log.drain(..cut);
        }
        let _ = store::save(&self.db, p);
        if p.state == PlanState::Closed {
            if let Some(oid) = p.emergency_oid {
                let now = now_ms();
                let mut seen = self.closed_emergency.lock();
                seen.retain(|_, t| now - *t < EMERGENCY_MEMORY_MS);
                seen.insert(oid, now);
            }
            plans.retain(|x| x.id != id);
        }
        Some(r)
    }

    pub fn plan_for(&self, coin: &str) -> Option<PositionPlan> {
        self.plans.read().iter().find(|p| p.coin == coin && p.state != PlanState::Closed).cloned()
    }

    pub fn open_plans(&self) -> Vec<PositionPlan> {
        self.plans.read().clone()
    }

    /// Pläne mit Positionen abgleichen: Einstieg erkannt, Position weg, Schutzstatus.
    fn sync(&self, snap: &AccountSnapshot) {
        let now = now_ms();
        let ids: Vec<i64> = self.plans.read().iter().map(|p| p.id).collect();
        for id in ids {
            let Some(p) = self.plans.read().iter().find(|p| p.id == id).cloned() else { continue };
            let pos = snap.positions.iter().find(|x| x.coin == p.coin && x.is_long == p.is_long);
            match (p.state, pos) {
                (PlanState::Pending, Some(pos)) => {
                    self.placed.lock().insert(id, now);
                    self.update_plan(id, |pl| {
                        pl.entry = pos.entry_px.or(pl.entry);
                        pl.size = pos.size;
                        pl.initial_size = pl.initial_size.max(pos.size);
                        pl.state = PlanState::Active;
                        push_log(pl, "entry", &format!("Position eröffnet: {} @ {}", pos.size, pos.entry_px.unwrap_or_default()));
                    });
                }
                (PlanState::Pending, None) => {
                    let entry_open = snap.open_orders.iter().any(|o| o.coin == p.coin && !o.reduce_only && o.is_buy == p.is_long);
                    if !entry_open && now - p.created_at > PENDING_GRACE_MS {
                        self.update_plan(id, |pl| {
                            pl.state = PlanState::Closed;
                            push_log(pl, "plan", "Einstieg nicht ausgeführt, Plan beendet");
                        });
                    }
                }
                (PlanState::Active | PlanState::Triggered, Some(pos)) => {
                    if pos.size != p.size || pos.entry_px != p.entry {
                        self.update_plan(id, |pl| {
                            pl.size = pos.size;
                            pl.entry = pos.entry_px.or(pl.entry);
                            pl.initial_size = pl.initial_size.max(pos.size);
                        });
                    }
                }
                (PlanState::Active | PlanState::Triggered, None) => {
                    let since = p.updated_at.min(p.created_at.max(now - 3_600_000));
                    let fills: Vec<_> = snap.fills.iter().filter(|f| f.coin == p.coin && f.time >= since).collect();
                    let by_emergency = p.emergency_oid.map(|o| fills.iter().any(|f| f.oid == o)).unwrap_or(false);
                    let by_stop = p.stop_oid.map(|o| fills.iter().any(|f| f.oid == o)).unwrap_or(false);
                    let reason = if by_emergency {
                        "Notfall-Stop ausgelöst"
                    } else if by_stop {
                        "Stop an der Börse ausgelöst"
                    } else if p.state == PlanState::Triggered {
                        "Lokaler Auftrag ausgeführt, Position geschlossen"
                    } else {
                        "Position geschlossen"
                    };
                    if by_emergency {
                        let body = format!("{}: Position über den Notfall-Stop an der Börse geschlossen", p.coin);
                        self.alarm("Notfall-Stop ausgelöst", &body);
                        self.remote(crate::remote::AlarmKind::Emergency, "Notfall-Stop ausgelöst", &body);
                    } else if by_stop {
                        self.notify(NoticeLevel::Warning, "Stop ausgelöst", &format!("{}: Stop an der Börse ausgeführt", p.coin));
                    }
                    {
                        let mut o = self.orphans.lock();
                        o.extend(p.targets.iter().filter_map(|t| t.oid));
                        o.extend(p.auto.as_ref().and_then(|a| a.trail_oid));
                        o.extend(p.emergency_oid);
                        o.extend(p.stop_oid);
                    }
                    self.update_plan(id, |pl| {
                        pl.state = PlanState::Closed;
                        push_log(pl, "close", reason);
                    });
                    self.journal_note(&p.coin, reason);
                }
                _ => {}
            }
        }
        self.update_protection(snap);
    }

    fn update_protection(&self, snap: &AccountSnapshot) {
        let plans = self.plans.read().clone();
        let mut rows = Vec::new();
        let mut reported = self.reported.lock();
        for pos in &snap.positions {
            let plan = plans.iter().find(|p| p.coin == pos.coin && p.is_long == pos.is_long);
            let has = plan::has_exchange_stop(&snap.open_orders, &pos.coin, pos.is_long);
            let mode = plan.map(|p| p.mode);
            let reason = match (mode, has) {
                (Some(StopMode::Stealth), true) => "Lokaler Stop, Notfall-Stop an der Börse",
                (Some(StopMode::Stealth), false) => "Notfall-Stop fehlt",
                (_, true) => "Stop an der Börse",
                (_, false) => "Kein Stop an der Börse",
            };
            if has {
                reported.remove(&pos.coin);
            } else if plan.is_none() && reported.insert(pos.coin.clone()) {
                drop_notice(self, &pos.coin);
            }
            rows.push(ProtectionRow {
                market_id: pos.market_id.clone(),
                coin: pos.coin.clone(),
                protected: has,
                mode,
                reason: reason.into(),
            });
        }
        reported.retain(|c| snap.positions.iter().any(|p| &p.coin == c));
        *self.protection.write() = rows;
    }

    pub fn state(&self) -> ProState {
        let protection = self.protection.read().clone();
        let unprotected = protection.iter().filter(|r| !r.protected).count() as u32;
        ProState {
            plans: self.plans.read().clone(),
            protection,
            unprotected,
            ws_down_since: *self.ws_down_since.lock(),
            awake: self.awake.load(Ordering::Relaxed),
        }
    }

    /// Sendet den Zustand an die UI, wenn er sich geändert hat.
    pub fn emit(&self) {
        let st = self.state();
        let key = serde_json::to_string(&st).unwrap_or_default();
        {
            let mut last = self.last_emit.lock();
            if *last == key {
                return;
            }
            *last = key;
        }
        self.hub.emit(AppEvent::Pro(Box::new(st)));
    }

    pub fn notify(&self, level: NoticeLevel, title: &str, body: &str) {
        self.hub.emit(AppEvent::Notice(Notice { level, title: title.into(), body: body.into() }));
    }

    /// Alarm: Ton und Hinweis in der UI, Mitteilung von macOS.
    pub fn alarm(&self, title: &str, body: &str) {
        tracing::warn!(title, "Alarm");
        self.hub.emit(AppEvent::Alarm(Notice { level: NoticeLevel::Error, title: title.into(), body: body.into() }));
        if let Some(app) = self.app.get() {
            crate::notify::send(app, title, body);
        }
    }

    pub fn remote(&self, kind: crate::remote::AlarmKind, title: &str, body: &str) {
        crate::remote::alarm(kind, title, body);
    }

    pub fn is_emergency_oid(&self, oid: u64) -> bool {
        self.plans.read().iter().any(|p| p.emergency_oid == Some(oid))
            || self.closed_emergency.lock().get(&oid).is_some_and(|t| now_ms() - *t < EMERGENCY_MEMORY_MS)
    }

    pub fn owns_oid(&self, oid: u64) -> bool {
        self.plans.read().iter().any(|p| p.emergency_oid == Some(oid) || p.targets.iter().any(|t| t.oid == Some(oid)))
    }

    pub fn journal_note(&self, coin: &str, text: &str) {
        let (Some(j), Some((net, acc))) = (crate::journal::get(), self.scope()) else { return };
        j.append_note(net, &acc, coin, text);
    }
}

fn drop_notice(e: &ProEngine, coin: &str) {
    let body = format!("{coin}: Position ohne Stop an der Börse und ohne lokalen Stop");
    e.notify(NoticeLevel::Warning, "Position ohne Stop", &body);
    if let Some(app) = e.app.get() {
        crate::notify::send(app, "Position ohne Stop", &body);
    }
}

pub fn push_log(p: &mut PositionPlan, kind: &str, text: &str) {
    p.log.push(PlanEvent { time: now_ms(), kind: kind.into(), text: text.into() });
}
