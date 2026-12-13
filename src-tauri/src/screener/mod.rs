pub mod calc;
pub mod filters;

use crate::db::Db;
use crate::market::universe::{now_ms, NEW_BADGE_MS};
use crate::network::Network;
use crate::state::AppState;
use crate::types::{Candle, FilterHits, MarketKind, NoticeLevel, ScreenerBatch, ScreenerFilter, ScreenerRow};
use calc::{Buf, Sample, HOUR_MS};
use parking_lot::{Mutex, RwLock};
use rust_decimal::Decimal;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

static SCREENER: OnceLock<Arc<Screener>> = OnceLock::new();

pub fn init(db: Arc<Db>) -> Arc<Screener> {
    SCREENER.get_or_init(|| Arc::new(Screener::new(db))).clone()
}

pub fn get() -> Option<Arc<Screener>> {
    SCREENER.get().cloned()
}

const CANDLE_GAP: Duration = Duration::from_secs(4);
const CANDLE_REFRESH_MS: i64 = 30 * 60_000;
const PRED_EVERY_MS: i64 = 60_000;
const ALARM_GAP_MS: i64 = 15 * 60_000;

struct Candles {
    at: i64,
    list: Vec<Candle>,
}

#[derive(Default)]
struct Inner {
    net: Option<Network>,
    bufs: HashMap<String, Buf>,
    candles: HashMap<String, Candles>,
    pred: HashMap<String, Decimal>,
    pred_at: i64,
    rows: Vec<ScreenerRow>,
    sent: HashMap<String, ScreenerRow>,
    sent_hits: HashMap<i64, Vec<String>>,
    hits: HashMap<i64, BTreeSet<String>>,
    complete: HashSet<String>,
    seeded: bool,
    alarm_at: HashMap<(i64, String), i64>,
}

pub struct Screener {
    db: Arc<Db>,
    app: OnceLock<AppHandle>,
    inner: Mutex<Inner>,
    sub: Mutex<Option<Channel<ScreenerBatch>>>,
    filters: RwLock<Vec<ScreenerFilter>>,
}

impl Screener {
    fn new(db: Arc<Db>) -> Self {
        let filters = filters::load(&db);
        Self { db, app: OnceLock::new(), inner: Mutex::new(Inner::default()), sub: Mutex::new(None), filters: RwLock::new(filters) }
    }

    fn state(&self) -> Option<tauri::State<'_, AppState>> {
        self.app.get()?.try_state::<AppState>()
    }

    pub fn start(self: &Arc<Self>, app: AppHandle) {
        let _ = self.app.set(app);
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut t = tokio::time::interval(Duration::from_millis(500));
            t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                t.tick().await;
                me.tick();
            }
        });
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                tokio::time::sleep(CANDLE_GAP).await;
                me.load_next().await;
            }
        });
    }

    pub fn active(&self) -> bool {
        crate::license::active() && (self.sub.lock().is_some() || self.filters.read().iter().any(|f| f.alarm))
    }

    pub fn filters(&self) -> Vec<ScreenerFilter> {
        let mut list = self.filters.read().clone();
        let names = filters::builtins();
        for f in list.iter_mut().filter(|f| f.builtin) {
            if let Some(b) = names.iter().find(|b| b.id == f.id) {
                f.name = b.name.clone();
            }
        }
        list
    }

    pub fn reload_filters(&self) -> Vec<ScreenerFilter> {
        let f = filters::load(&self.db);
        *self.filters.write() = f.clone();
        self.inner.lock().sent_hits.clear();
        f
    }

    pub fn db(&self) -> &Db {
        &self.db
    }

    pub fn open(&self, ch: Channel<ScreenerBatch>) {
        let mut inner = self.inner.lock();
        inner.sent.clear();
        inner.sent_hits.clear();
        *self.sub.lock() = Some(ch);
    }

    pub fn close(&self) {
        *self.sub.lock() = None;
    }

    fn tick(&self) {
        let Some(st) = self.state() else { return };
        let core = st.core();
        let now = now_ms();
        let mut inner = self.inner.lock();
        if inner.net != Some(core.net) {
            *inner = Inner { net: Some(core.net), ..Default::default() };
        }
        let uni = core.universe.state.read();
        let fresh_after = uni.baseline.map(|b| b + 5 * 60_000);
        let mut rows = Vec::with_capacity(uni.stored.len());
        let Inner { bufs, candles: all_candles, pred, .. } = &mut *inner;
        for s in uni.stored.values().filter(|s| !s.delisted && s.market.kind != MarketKind::Outcome) {
            let m = &s.market;
            let Some(ctx) = uni.ctxs.get(&m.id) else { continue };
            let px = ctx.mark_px.or(ctx.mid_px);
            let Some(p) = px else { continue };
            let buf = bufs.entry(m.id.clone()).or_default();
            buf.push(Sample { t: now, px: p, vlm: ctx.day_ntl_vlm, oi: ctx.open_interest });
            let buf: &Buf = buf;
            let candles = all_candles.get(&m.id);
            let live: Vec<Decimal> = candles
                .map(|c| buf.minute.iter().filter(|x| x.t >= c.at).map(|x| x.px).chain(std::iter::once(p)).collect())
                .unwrap_or_default();
            let range = candles.map(|c| calc::range24(&c.list, &live, now)).unwrap_or_default();
            let rel_vol = candles.and_then(|c| {
                let hour = now - now.rem_euclid(HOUR_MS);
                let has_cur = c.list.iter().any(|x| x.t == hour);
                let since = if has_cur { c.at } else { hour };
                let base = buf.at(since, false, 2 * calc::MINUTE_MS).and_then(|x| x.vlm);
                let extra = match (base, ctx.day_ntl_vlm) {
                    (Some(b), Some(n)) if !p.is_zero() => (n - b) / p,
                    _ if has_cur => Decimal::ZERO,
                    _ => return None,
                };
                calc::rel_vol(&c.list, now, extra)
            });
            let breakout = match (range.high_prev, range.low_prev) {
                (Some(h), Some(l)) => p > h || p < l,
                _ => false,
            };
            let is_new = fresh_after.map(|f| s.first_seen > f).unwrap_or(false) && now - s.first_seen < NEW_BADGE_MS;
            rows.push(ScreenerRow {
                market_id: m.id.clone(),
                coin: m.coin.clone(),
                display: m.display.clone(),
                kind: m.kind,
                dex: m.dex.clone(),
                px: Some(p),
                chg5m: calc::change(buf, p, now, 5 * calc::MINUTE_MS),
                chg1h: calc::change(buf, p, now, HOUR_MS),
                chg24h: ctx.prev_day_px.and_then(|prev| calc::pct(p, prev)),
                vol24h: ctx.day_ntl_vlm.map(|v| v.round_dp(0)),
                rel_vol,
                funding: ctx.funding.map(|f| (f * Decimal::ONE_HUNDRED).round_dp(4)),
                funding_pred: pred.get(&m.coin).map(|f| (f * Decimal::ONE_HUNDRED).round_dp(4)),
                oi_usd: ctx.open_interest.map(|oi| (oi * p).round_dp(0)),
                oi_chg1h: ctx.open_interest.and_then(|oi| calc::oi_change(buf, oi, now)),
                dist_high_pct: range.high.and_then(|h| calc::pct(h, p)),
                dist_low_pct: range.low.and_then(|l| calc::pct(p, l)),
                mark_oracle_pct: match (ctx.mark_px, ctx.oracle_px) {
                    (Some(mk), Some(o)) => calc::pct(mk, o),
                    _ => None,
                },
                max_lev: m.max_leverage,
                is_new,
                breakout,
            });
        }
        drop(uni);
        inner.bufs.retain(|id, _| rows.iter().any(|r| &r.market_id == id));
        let complete: HashSet<String> = rows.iter().filter(|r| inner.candles.contains_key(&r.market_id)).map(|r| r.market_id.clone()).collect();
        self.evaluate(&mut inner, &rows, &complete, now);
        inner.complete = complete;
        inner.rows = rows;
        self.emit(&mut inner);
    }

    fn evaluate(&self, inner: &mut Inner, rows: &[ScreenerRow], complete: &HashSet<String>, now: i64) {
        let filters = self.filters.read().clone();
        let mut fired: Vec<(String, String)> = Vec::new();
        for f in &filters {
            let next: BTreeSet<String> = rows.iter().filter(|r| calc::matches(r, &f.conds)).map(|r| r.market_id.clone()).collect();
            if f.alarm && inner.seeded {
                let prev = inner.hits.get(&f.id);
                for id in next.iter().filter(|id| prev.map(|p| !p.contains(*id)).unwrap_or(true)) {
                    if !inner.complete.contains(id) || !complete.contains(id) {
                        continue;
                    }
                    let key = (f.id, id.clone());
                    if inner.alarm_at.get(&key).map(|t| now - t < ALARM_GAP_MS).unwrap_or(false) {
                        continue;
                    }
                    inner.alarm_at.insert(key, now);
                    let name = rows.iter().find(|r| &r.market_id == id).map(|r| r.display.clone()).unwrap_or_else(|| id.clone());
                    fired.push((f.name.clone(), name));
                }
            }
            inner.hits.insert(f.id, next);
        }
        inner.hits.retain(|id, _| filters.iter().any(|f| f.id == *id));
        inner.seeded = true;
        for (filter, market) in fired {
            self.alarm(&filter, &market);
        }
    }

    fn alarm(&self, filter: &str, market: &str) {
        let title = format!("Screener: {filter}");
        let body = crate::tr!("{} ist neu im Filter", market);
        if let Some(app) = self.app.get() {
            crate::notify::send(app, &title, &body);
        }
        if let Some(e) = crate::pro::get() {
            e.notify(NoticeLevel::Info, &title, &body);
            e.remote(crate::remote::AlarmKind::Screener, &title, &body);
        }
    }

    fn emit(&self, inner: &mut Inner) {
        let sub = self.sub.lock().clone();
        let Some(ch) = sub else { return };
        let full = inner.sent.is_empty();
        let mut batch = ScreenerBatch { full, ..Default::default() };
        for r in &inner.rows {
            if inner.sent.get(&r.market_id) != Some(r) {
                batch.rows.push(r.clone());
            }
        }
        let ids: HashSet<&String> = inner.rows.iter().map(|r| &r.market_id).collect();
        batch.removed = inner.sent.keys().filter(|k| !ids.contains(k)).cloned().collect();
        for (id, set) in &inner.hits {
            let list: Vec<String> = set.iter().cloned().collect();
            if inner.sent_hits.get(id) != Some(&list) {
                batch.hits.push(FilterHits { id: *id, markets: list });
            }
        }
        if !full && batch.rows.is_empty() && batch.removed.is_empty() && batch.hits.is_empty() {
            return;
        }
        batch.candles_loaded = inner.candles.len() as u32;
        batch.markets = inner.rows.len() as u32;
        if ch.send(batch.clone()).is_err() {
            *self.sub.lock() = None;
            return;
        }
        for r in batch.rows {
            inner.sent.insert(r.market_id.clone(), r);
        }
        for id in batch.removed {
            inner.sent.remove(&id);
        }
        for h in batch.hits {
            inner.sent_hits.insert(h.id, h.markets);
        }
    }

    async fn load_next(&self) {
        if !self.active() {
            return;
        }
        let Some(st) = self.state() else { return };
        let core = st.core();
        let now = now_ms();
        if now - self.inner.lock().pred_at > PRED_EVERY_MS {
            self.inner.lock().pred_at = now;
            self.load_predicted(&core).await;
            return;
        }
        let next = {
            let inner = self.inner.lock();
            let mut list: Vec<&ScreenerRow> = inner
                .rows
                .iter()
                .filter(|r| inner.candles.get(&r.market_id).map(|c| now - c.at > CANDLE_REFRESH_MS).unwrap_or(true))
                .collect();
            list.sort_by(|a, b| {
                let ka = (a.kind != MarketKind::Perp, inner.candles.contains_key(&a.market_id));
                let kb = (b.kind != MarketKind::Perp, inner.candles.contains_key(&b.market_id));
                ka.cmp(&kb).then(b.vol24h.cmp(&a.vol24h))
            });
            list.first().map(|r| (r.market_id.clone(), r.coin.clone()))
        };
        let Some((id, coin)) = next else { return };
        let start = now - now.rem_euclid(HOUR_MS) - 25 * HOUR_MS;
        match core.ex.candles(&coin, "1h", start, now).await {
            Ok(list) => {
                self.inner.lock().candles.insert(id, Candles { at: now, list });
            }
            Err(e) => {
                tracing::debug!(%e, coin, "Screener-Kerzen nicht geladen");
                self.inner.lock().candles.insert(id, Candles { at: now - CANDLE_REFRESH_MS + 5 * 60_000, list: vec![] });
            }
        }
    }

    pub async fn predicted(&self, coin: &str) -> Option<Decimal> {
        let stale = now_ms() - self.inner.lock().pred_at > PRED_EVERY_MS;
        if stale {
            let core = self.state()?.core();
            self.inner.lock().pred_at = now_ms();
            self.load_predicted(&core).await;
        }
        self.inner.lock().pred.get(coin).copied()
    }

    async fn load_predicted(&self, core: &crate::core::Core) {
        let Ok(v) = core.hl.info.info("predictedFundings").await else { return };
        let mut map = HashMap::new();
        for row in v.as_array().into_iter().flatten() {
            let (Some(coin), Some(list)) = (row.get(0).and_then(|c| c.as_str()), row.get(1).and_then(|l| l.as_array())) else { continue };
            for e in list {
                if e.get(0).and_then(|x| x.as_str()) == Some("HlPerp") {
                    if let Some(r) = e.get(1).and_then(hourly_rate) {
                        map.insert(coin.to_string(), r);
                    }
                }
            }
        }
        self.inner.lock().pred = map;
    }
}

pub(crate) fn hourly_rate(d: &serde_json::Value) -> Option<Decimal> {
    let r = d.get("fundingRate").and_then(crate::hl::wire::dec)?;
    let hours = d.get("fundingIntervalHours").and_then(|h| h.as_u64()).filter(|h| *h > 0).unwrap_or(1);
    Some(r / Decimal::from(hours))
}
