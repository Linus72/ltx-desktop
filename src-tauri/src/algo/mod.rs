pub mod pair;
pub mod run;
pub mod store;

use crate::db::Db;
use crate::error::{AppError, Result};
use crate::hub::Hub;
use crate::market::rounding::round_sz;
use crate::market::universe::now_ms;
use crate::network::Network;
use crate::state::AppState;
use crate::trading::exec::{self, Env};
use crate::types::{
    AlgoKind, AlgoLog, AlgoOrder, AlgoParams, AlgoState, AlgoStatus, AppEvent, MarketKind, NoticeLevel, OrderDraft, OrderKind, Pair,
    SizeUnit, Tif,
};
use parking_lot::{Mutex, RwLock};
use rust_decimal::Decimal;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Manager};

static ENGINE: OnceLock<Arc<AlgoEngine>> = OnceLock::new();

pub fn init(db: Arc<Db>, hub: Arc<Hub>) -> Arc<AlgoEngine> {
    ENGINE.get_or_init(|| Arc::new(AlgoEngine::new(db, hub))).clone()
}

pub fn get() -> Option<Arc<AlgoEngine>> {
    ENGINE.get().cloned()
}

const LOG_KEEP: usize = 60;
const MIN_SLICE_GAP_MS: i64 = 5_000;

pub struct AlgoEngine {
    db: Arc<Db>,
    hub: Arc<Hub>,
    app: OnceLock<AppHandle>,
    scope: Mutex<Option<(Network, String)>>,
    algos: RwLock<Vec<AlgoOrder>>,
    pairs: RwLock<Vec<Pair>>,
    last_emit: Mutex<String>,
    stats: Mutex<HashMap<(String, String), (i64, pair::Stats)>>,
    leverage: Mutex<HashMap<String, (i64, u32)>>,
    pair_busy: Mutex<HashSet<i64>>,
}

pub(crate) fn log(a: &mut AlgoOrder, text: impl Into<String>) {
    a.log.push(AlgoLog { time: now_ms(), text: text.into() });
    if a.log.len() > LOG_KEEP {
        let cut = a.log.len() - LOG_KEEP;
        a.log.drain(..cut);
    }
}

pub(crate) fn kind_label(k: AlgoKind) -> &'static str {
    match k {
        AlgoKind::Twap => "TWAP",
        AlgoKind::Iceberg => "Iceberg",
    }
}

pub(crate) fn slice_draft(p: &AlgoParams, tif: Tif, px: Decimal, sz: Decimal) -> OrderDraft {
    OrderDraft {
        market_id: p.market_id.clone(),
        side: p.side,
        kind: OrderKind::Limit,
        tif,
        px: Some(px),
        trigger_px: None,
        size: Some(sz),
        size_unit: SizeUnit::Base,
        size_pct: None,
        reduce_only: p.reduce_only,
        tp: None,
        tps: None,
        sl: None,
        scale: None,
        twap: None,
        setup: None,
        stop_mode: None,
        auto: None,
        targets: None,
    }
}

impl AlgoEngine {
    fn new(db: Arc<Db>, hub: Arc<Hub>) -> Self {
        Self {
            db,
            hub,
            app: OnceLock::new(),
            scope: Mutex::new(None),
            algos: RwLock::new(Vec::new()),
            pairs: RwLock::new(Vec::new()),
            last_emit: Mutex::new(String::new()),
            stats: Mutex::new(HashMap::new()),
            leverage: Mutex::new(HashMap::new()),
            pair_busy: Mutex::new(HashSet::new()),
        }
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
    }

    pub fn running(&self) -> usize {
        self.algos.read().iter().filter(|a| matches!(a.status, AlgoStatus::Running | AlgoStatus::Waiting)).count()
    }

    pub(crate) fn ensure_scope(&self) -> Option<(Network, String)> {
        let scope = crate::pro::get().and_then(|p| p.scope());
        let mut cur = self.scope.lock();
        if *cur == scope {
            return scope;
        }
        let now = now_ms();
        for a in self.algos.write().iter_mut().filter(|a| matches!(a.status, AlgoStatus::Running | AlgoStatus::Waiting)) {
            a.status = AlgoStatus::Restart;
            a.reason = Some("Pausiert (Kontowechsel)".into());
            a.updated = now;
            let _ = store::save_algo(&self.db, a);
        }
        *cur = scope.clone();
        let (mut algos, pairs) = match &scope {
            Some((net, acc)) => (store::load_algos(&self.db, *net, acc), store::load_pairs(&self.db, *net, acc)),
            None => (vec![], vec![]),
        };
        for a in algos.iter_mut().filter(|a| matches!(a.status, AlgoStatus::Running | AlgoStatus::Waiting)) {
            a.status = AlgoStatus::Restart;
            a.reason = Some("Pausiert (Neustart)".into());
            a.updated = now;
            log(a, "Nach Neustart angehalten");
            let _ = store::save_algo(&self.db, a);
        }
        *self.algos.write() = algos;
        *self.pairs.write() = pairs;
        scope
    }

    pub fn algo(&self, id: i64) -> Option<AlgoOrder> {
        self.algos.read().iter().find(|a| a.id == id).cloned()
    }

    pub(crate) fn update_algo<R>(&self, id: i64, f: impl FnOnce(&mut AlgoOrder) -> R) -> Option<R> {
        let mut list = self.algos.write();
        let a = list.iter_mut().find(|a| a.id == id)?;
        let r = f(a);
        a.updated = now_ms();
        if let Err(e) = store::save_algo(&self.db, a) {
            tracing::warn!(%e, "Algo-Auftrag nicht gespeichert");
        }
        Some(r)
    }

    pub(crate) fn notify(&self, level: NoticeLevel, title: &str, body: &str) {
        if let Some(p) = crate::pro::get() {
            p.notify(level, title, body);
        }
    }

    pub(crate) fn alarm(&self, title: &str, body: &str) {
        if let Some(p) = crate::pro::get() {
            p.alarm(title, body);
        }
    }

    pub async fn submit(&self, st: &AppState, mut p: AlgoParams) -> Result<AlgoOrder> {
        let (net, account) = self.ensure_scope().ok_or_else(|| AppError::Invalid("Kein aktives Konto".into()))?;
        let core = st.core();
        let settings = st.settings();
        let m = core.universe.market(&p.market_id).ok_or_else(|| AppError::UnknownMarket(p.market_id.clone()))?;
        if m.kind == MarketKind::Outcome {
            return Err(AppError::Invalid("Algo-Aufträge nicht für Outcome-Märkte".into()));
        }
        p.total = round_sz(&m, p.total);
        if p.total <= Decimal::ZERO {
            return Err(AppError::Invalid("Gesamtgröße fehlt".into()));
        }
        if p.jitter_pct < Decimal::ZERO || p.jitter_pct > Decimal::from(50) {
            return Err(AppError::Invalid("Streuung 0 bis 50 %".into()));
        }
        if p.reduce_only {
            p.sl = None;
        }
        if p.sl.is_some() && m.kind != MarketKind::Perp {
            return Err(AppError::Invalid("Stop nur für Perps".into()));
        }
        if p.sl.is_some() && p.stop_mode.is_none() {
            p.stop_mode = Some(settings.pro.stop_mode);
        }
        let slice_sz = match p.kind {
            AlgoKind::Twap => {
                if !(1..=10_080).contains(&p.minutes) {
                    return Err(AppError::Invalid("Dauer 1 Minute bis 7 Tage".into()));
                }
                if !(2..=2_000).contains(&p.slices) {
                    return Err(AppError::Invalid("2 bis 2000 Slices".into()));
                }
                if (p.minutes as i64) * 60_000 / (p.slices as i64) < MIN_SLICE_GAP_MS {
                    return Err(AppError::Invalid("Abstand zwischen Slices mindestens 5 s".into()));
                }
                p.total / Decimal::from(p.slices)
            }
            AlgoKind::Iceberg => {
                let v = p.visible.filter(|v| *v > Decimal::ZERO && *v < p.total).ok_or_else(|| AppError::Invalid("Sichtbare Größe muss kleiner als die Gesamtgröße sein".into()))?;
                if p.limit_px.is_none() {
                    return Err(AppError::Invalid("Iceberg braucht einen Limitpreis".into()));
                }
                v
            }
        };
        let book = crate::pro::protect::book(st, &m.id);
        let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: book.as_ref() };
        let total = OrderDraft {
            kind: if p.limit_px.is_some() { OrderKind::Limit } else { OrderKind::Market },
            tif: Tif::Gtc,
            sl: p.sl,
            stop_mode: p.sl.and(p.stop_mode),
            ..slice_draft(&p, Tif::Gtc, p.limit_px.unwrap_or_default(), p.total)
        };
        let total = OrderDraft { px: p.limit_px, ..total };
        let pv = exec::precheck(&env, &total)?;
        let ref_px = p.limit_px.or(pv.est_px).or(pv.px).or_else(|| core.universe.ctx(&m.id).and_then(|c| c.mark_px.or(c.mid_px))).unwrap_or_default();
        let slice = slice_draft(&p, Tif::Ioc, ref_px, round_sz(&m, slice_sz));
        if let Some(e) = exec::preview_only(&env, &slice)?.errors.first() {
            return Err(AppError::Invalid(format!("Einzelne Slice: {e}")));
        }
        let now = now_ms();
        let mut a = AlgoOrder {
            net,
            account,
            coin: m.coin.clone(),
            display: m.display.clone(),
            params: p.clone(),
            status: AlgoStatus::Running,
            next_at: now,
            created: now,
            updated: now,
            ..Default::default()
        };
        log(&mut a, format!("{} gestartet: {} {}", kind_label(p.kind), p.total, m.display));
        store::insert_algo(&self.db, &mut a)?;
        let risk = p.sl.map(|s| (ref_px - s).abs() * p.total);
        exec::remember_intent(&env, &m.coin, p.sl, None, risk, None);
        self.algos.write().push(a.clone());
        self.emit_now(st);
        Ok(a)
    }

    pub async fn pause(&self, st: &AppState, id: i64) -> Result<()> {
        let a = self.algo(id).ok_or_else(|| AppError::Invalid("Auftrag fehlt".into()))?;
        if !matches!(a.status, AlgoStatus::Running | AlgoStatus::Waiting) {
            return Ok(());
        }
        self.update_algo(id, |x| {
            x.status = AlgoStatus::Paused;
            x.reason = Some("Pausiert".into());
            log(x, "Pausiert");
        });
        self.cancel_clip(st, id).await;
        self.emit_now(st);
        Ok(())
    }

    pub async fn pause_all(&self, st: &AppState) -> usize {
        let ids: Vec<i64> = self.algos.read().iter().filter(|a| matches!(a.status, AlgoStatus::Running | AlgoStatus::Waiting)).map(|a| a.id).collect();
        let mut n = 0;
        for id in ids {
            if self.pause(st, id).await.is_ok() {
                n += 1;
            }
        }
        n
    }

    pub async fn resume(&self, st: &AppState, id: i64) -> Result<()> {
        let a = self.algo(id).ok_or_else(|| AppError::Invalid("Auftrag fehlt".into()))?;
        if !matches!(a.status, AlgoStatus::Paused | AlgoStatus::Restart) {
            return Ok(());
        }
        if a.check_from.is_some() {
            return Err(AppError::Invalid("Fills werden noch abgeglichen, bitte einige Sekunden warten".into()));
        }
        let core = st.core();
        let m = core.universe.market(&a.params.market_id).ok_or_else(|| AppError::UnknownMarket(a.params.market_id.clone()))?;
        let settings = st.settings();
        let book = crate::pro::protect::book(st, &m.id);
        let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: book.as_ref() };
        let rest = round_sz(&m, a.params.total - a.filled);
        if !rest.is_zero() && !a.params.reduce_only {
            let d = OrderDraft {
                kind: if a.params.limit_px.is_some() { OrderKind::Limit } else { OrderKind::Market },
                px: a.params.limit_px,
                sl: a.params.sl,
                stop_mode: a.params.sl.and(a.params.stop_mode),
                ..slice_draft(&a.params, Tif::Gtc, Decimal::ZERO, rest)
            };
            exec::precheck(&env, &d)?;
        }
        self.update_algo(id, |x| {
            x.status = AlgoStatus::Running;
            x.reason = None;
            x.errors = 0;
            x.next_at = now_ms();
            log(x, "Fortgesetzt");
        });
        self.emit_now(st);
        Ok(())
    }

    pub async fn cancel(&self, st: &AppState, id: i64) -> Result<()> {
        let a = self.algo(id).ok_or_else(|| AppError::Invalid("Auftrag fehlt".into()))?;
        if !a.status.open() {
            return Ok(());
        }
        self.update_algo(id, |x| {
            x.status = AlgoStatus::Cancelled;
            x.reason = None;
            log(x, format!("Abgebrochen bei {} von {}", x.filled, x.params.total));
        });
        self.cancel_clip(st, id).await;
        self.emit_now(st);
        Ok(())
    }

    pub(crate) async fn cancel_clip(&self, st: &AppState, id: i64) {
        let Some(oid) = self.algo(id).and_then(|a| a.clip_oid) else { return };
        self.update_algo(id, |x| x.clip_cancelled = true);
        let core = st.core();
        let settings = st.settings();
        let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: None };
        if let Err(e) = exec::cancel(&env, &[oid]).await {
            if st.accounts.snapshot.read().open_orders.iter().any(|o| o.oid == oid) {
                self.update_algo(id, |x| log(x, format!("Clip nicht storniert: {e}")));
                self.alarm("Iceberg-Clip offen", &format!("Clip {oid} ließ sich nicht stornieren: {e}"));
            }
        }
    }

    pub(crate) fn may_send(&self, id: i64) -> bool {
        let live = self.algo(id).map(|a| matches!(a.status, AlgoStatus::Running | AlgoStatus::Waiting)).unwrap_or(false);
        live && crate::pro::get().and_then(|p| p.scope()) == *self.scope.lock()
    }

    async fn tick(self: &Arc<Self>) {
        let Some(app) = self.app.get() else { return };
        let Some(st) = app.try_state::<AppState>() else { return };
        if self.ensure_scope().is_none() {
            self.emit_now(&st);
            return;
        }
        let list: Vec<AlgoOrder> = self.algos.read().clone();
        for a in list {
            match a.status {
                AlgoStatus::Running | AlgoStatus::Waiting => match a.params.kind {
                    AlgoKind::Twap => self.step_twap(&st, a.clone()).await,
                    AlgoKind::Iceberg => self.step_iceberg(&st, a.clone()).await,
                },
                _ if a.check_from.is_some() => {
                    self.reconcile(&st, &a).await;
                }
                _ if a.clip_oid.is_some() && a.clip_cancelled => {
                    self.settle_clip(&st, &a);
                }
                _ => {}
            }
            if let Some(fresh) = self.algo(a.id) {
                self.protect(&st, &fresh).await;
            }
        }
        self.watch_pairs(&st);
        self.emit_now(&st);
    }

    pub fn state(&self, st: &AppState) -> AlgoState {
        AlgoState { algos: self.algos.read().clone(), pairs: self.views(st) }
    }

    pub(crate) fn emit_now(&self, st: &AppState) {
        let s = self.state(st);
        let key = serde_json::to_string(&s).unwrap_or_default();
        {
            let mut last = self.last_emit.lock();
            if *last == key {
                return;
            }
            *last = key;
        }
        self.hub.emit(AppEvent::Algo(Box::new(s)));
    }
}
