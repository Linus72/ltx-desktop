use crate::db::Db;
use crate::error::Result;
use crate::exchange::{Exchange, StreamEvent};
use crate::types::{Market, MarketCtx, MarketEntry, PerpDexInfo, StoredMarket, Universe, UniverseDiff};
use parking_lot::RwLock;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

pub const NEW_BADGE_MS: i64 = 7 * 24 * 60 * 60 * 1000;
pub const REFRESH: Duration = Duration::from_secs(60);
pub const LIVE_MIN_GAP: Duration = Duration::from_secs(10);

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Default)]
pub struct UniverseState {
    pub stored: HashMap<String, StoredMarket>,
    pub by_coin: HashMap<String, String>,
    pub perp_dexs: Vec<PerpDexInfo>,
    pub categories: Vec<String>,
    pub ctxs: HashMap<String, MarketCtx>,
    pub updated_at: i64,
    pub had_cache: bool,
    pub baseline: Option<i64>,
}

pub struct UniverseService {
    pub state: RwLock<UniverseState>,
    baseline_key: String,
}

const BASELINE_SLACK_MS: i64 = 5 * 60 * 1000;

impl UniverseService {
    pub fn new(db: &Db, net: crate::network::Network) -> Self {
        let mut st = UniverseState::default();
        if let Ok(list) = db.load_markets(net) {
            st.had_cache = !list.is_empty();
            for m in list {
                st.by_coin.insert(m.market.coin.clone(), m.market.id.clone());
                st.stored.insert(m.market.id.clone(), m);
            }
        }
        let baseline_key = format!("universe_baseline:{}", net.as_str());
        st.baseline = db.get::<i64>(&baseline_key).ok().flatten();
        if st.baseline.is_none() {
            if let Some(min) = st.stored.values().map(|s| s.first_seen).min() {
                st.baseline = Some(min);
                let _ = db.set(&baseline_key, &min);
            }
        }
        Self { state: RwLock::new(st), baseline_key }
    }

    pub fn market(&self, id: &str) -> Option<Market> {
        self.state.read().stored.get(id).map(|s| s.market.clone())
    }

    pub fn market_by_coin(&self, coin: &str) -> Option<Market> {
        let st = self.state.read();
        st.by_coin.get(coin).and_then(|id| st.stored.get(id)).map(|s| s.market.clone())
    }

    pub fn ctx(&self, id: &str) -> Option<MarketCtx> {
        self.state.read().ctxs.get(id).cloned()
    }

    pub fn snapshot(&self, favorites: &HashSet<String>) -> Universe {
        let st = self.state.read();
        let now = now_ms();
        let mut markets: Vec<MarketEntry> = st
            .stored
            .values()
            .map(|s| {
                let mut market = s.market.clone();
                market.delisted = s.delisted || market.delisted;
                let fresh = st.baseline.map(|b| s.first_seen > b + BASELINE_SLACK_MS).unwrap_or(false);
                MarketEntry {
                    is_new: fresh && now - s.first_seen < NEW_BADGE_MS,
                    favorite: favorites.contains(&market.id),
                    first_seen: s.first_seen,
                    market,
                }
            })
            .collect();
        markets.sort_by(|a, b| a.market.id.cmp(&b.market.id));
        Universe {
            markets,
            perp_dexs: st.perp_dexs.clone(),
            categories: st.categories.clone(),
            updated_at: st.updated_at,
        }
    }

    pub async fn refresh(&self, ex: &dyn Exchange, db: &Db) -> Result<UniverseDiff> {
        let data = ex.load_universe().await?;
        let now = now_ms();
        let mut added = Vec::new();
        let mut delisted = Vec::new();
        let changed: Vec<StoredMarket>;
        {
            let mut st = self.state.write();
            let fresh: HashSet<String> = data.markets.iter().map(|m| m.id.clone()).collect();
            let mut out = Vec::new();
            for m in data.markets {
                let prev = st.stored.get(&m.id);
                let first_seen = prev.map(|p| p.first_seen).unwrap_or(now);
                if prev.is_none() && st.had_cache {
                    added.push(m.id.clone());
                }
                let was_delisted = prev.map(|p| p.delisted).unwrap_or(false);
                if m.delisted && !was_delisted && prev.is_some() {
                    delisted.push(m.id.clone());
                }
                let s = StoredMarket { delisted: m.delisted, first_seen, last_seen: now, market: m };
                out.push(s);
            }
            for (id, s) in st.stored.iter() {
                if !fresh.contains(id) && !s.delisted {
                    let mut s2 = s.clone();
                    s2.delisted = true;
                    s2.market.delisted = true;
                    delisted.push(id.clone());
                    out.push(s2);
                }
            }
            for s in &out {
                st.by_coin.insert(s.market.coin.clone(), s.market.id.clone());
                st.stored.insert(s.market.id.clone(), s.clone());
            }
            for (id, c) in data.ctxs {
                st.ctxs.insert(id, c);
            }
            st.perp_dexs = data.perp_dexs;
            st.categories = data.categories;
            st.updated_at = now;
            st.had_cache = true;
            changed = out;
        }
        db.upsert_markets(ex.network(), &changed)?;
        let first_load = {
            let mut st = self.state.write();
            if st.baseline.is_none() {
                st.baseline = Some(now);
                true
            } else {
                false
            }
        };
        if first_load {
            db.set(&self.baseline_key, &now)?;
        }
        Ok(UniverseDiff { added, delisted })
    }

    pub fn apply_ctxs(&self, items: Vec<(String, MarketCtx)>) -> (Vec<(String, MarketCtx)>, Vec<String>) {
        let mut st = self.state.write();
        let mut out = Vec::with_capacity(items.len());
        let mut unknown = Vec::new();
        for (coin, ctx) in items {
            let Some(id) = st.by_coin.get(&coin).cloned() else {
                unknown.push(coin);
                continue;
            };
            if st.ctxs.get(&id) != Some(&ctx) {
                st.ctxs.insert(id.clone(), ctx.clone());
                out.push((id, ctx));
            }
        }
        (out, unknown)
    }

    pub fn knows_coin(&self, coin: &str) -> bool {
        self.state.read().by_coin.contains_key(coin)
    }
}

pub fn spawn(
    svc: Arc<UniverseService>,
    ex: Arc<dyn Exchange>,
    db: Arc<Db>,
    on_diff: impl Fn(UniverseDiff, bool) + Send + Sync + 'static,
    on_ctx: impl Fn(Vec<(String, MarketCtx)>) + Send + Sync + 'static,
    on_err: impl Fn(String) + Send + Sync + 'static,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut ctx_rx = ex.all_ctx_stream();
        let mut tick = tokio::time::interval(REFRESH);
        let mut failures = 0u32;
        let mut initial = true;
        let mut last_refresh = tokio::time::Instant::now();
        let mut pending: HashSet<String> = HashSet::new();
        let mut ignored: HashSet<String> = HashSet::new();
        loop {
            let early = !pending.is_empty() && last_refresh.elapsed() >= LIVE_MIN_GAP;
            tokio::select! {
                _ = tick.tick() => {}
                _ = std::future::ready(()), if early => {
                    tracing::info!(coins = ?pending, "Neue Märkte im Live-Strom, gleiche Universum ab");
                }
                ev = ctx_rx.recv() => {
                    match ev {
                        Some(StreamEvent::Data(items)) => {
                            let (changed, unknown) = svc.apply_ctxs(items);
                            if !changed.is_empty() { on_ctx(changed); }
                            pending.extend(unknown.into_iter().filter(|c| !c.starts_with('#') && !ignored.contains(c)));
                        }
                        Some(StreamEvent::Reset) => {}
                        None => { ctx_rx = ex.all_ctx_stream(); tokio::time::sleep(Duration::from_secs(1)).await; }
                    }
                    continue;
                }
            }
            last_refresh = tokio::time::Instant::now();
            tick.reset();
            match svc.refresh(ex.as_ref(), &db).await {
                Ok(diff) => {
                    failures = 0;
                    on_diff(diff, initial);
                    initial = false;
                    ignored.extend(pending.drain().filter(|c| !svc.knows_coin(c)));
                }
                Err(e) => {
                    tracing::warn!(error = %e, "Universum konnte nicht geladen werden");
                    failures += 1;
                    if failures == 1 { on_err(e.to_string()); }
                }
            }
        }
    })
}
