use crate::exchange::Exchange;
use crate::hl::Hyperliquid;
use crate::market::universe::{now_ms, UniverseService};
use crate::network::Network;
use crate::types::{AccountSnapshot, Candle, PortfolioRisk, RiskAsset};
use parking_lot::Mutex;
use rust_decimal::{Decimal, MathematicalOps};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

const TTL_MS: i64 = 30 * 60_000;
const DAYS: i64 = 30;
const MIN_N: usize = 30;
pub const BENCH: &str = "BTC";

type Returns = Arc<HashMap<i64, Decimal>>;

type Cache = HashMap<(Network, String), (i64, Returns)>;

static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn log_returns(c: &[Candle]) -> HashMap<i64, Decimal> {
    c.windows(2)
        .filter(|w| w[0].c > Decimal::ZERO && w[1].c > Decimal::ZERO)
        .map(|w| (w[1].t, (w[1].c / w[0].c).ln()))
        .collect()
}

fn cached(net: Network, coin: &str) -> Option<Returns> {
    CACHE.lock().get(&(net, coin.to_string())).map(|(_, r)| r.clone())
}

fn stale(net: Network, coin: &str, now: i64) -> bool {
    CACHE.lock().get(&(net, coin.to_string())).map(|(at, _)| now - at > TTL_MS).unwrap_or(true)
}

pub async fn warm(hl: &Hyperliquid, coins: &[String]) {
    let net = hl.network();
    let now = now_ms();
    let mut need: Vec<String> = coins.iter().filter(|c| stale(net, c, now)).cloned().collect();
    need.sort();
    need.dedup();
    let start = now - DAYS * 86_400_000;
    let jobs = need.iter().map(|c| async move { (c.clone(), hl.candles(c, "1h", start, now).await) });
    for (coin, res) in futures_util::future::join_all(jobs).await {
        match res {
            Ok(c) => {
                CACHE.lock().insert((net, coin), (now, Arc::new(log_returns(&c))));
            }
            Err(e) => tracing::warn!(%coin, %e, "Kerzen für Korrelation nicht ladbar"),
        }
    }
}

pub struct Pair {
    pub corr: Option<Decimal>,
    pub beta: Option<Decimal>,
}

pub(crate) fn stats(a: &HashMap<i64, Decimal>, b: &HashMap<i64, Decimal>) -> Pair {
    let xy: Vec<(Decimal, Decimal)> = a.iter().filter_map(|(t, x)| b.get(t).map(|y| (*x, *y))).collect();
    if xy.len() < MIN_N {
        return Pair { corr: None, beta: None };
    }
    let n = Decimal::from(xy.len() as u64);
    let ma = xy.iter().map(|p| p.0).sum::<Decimal>() / n;
    let mb = xy.iter().map(|p| p.1).sum::<Decimal>() / n;
    let (mut cov, mut va, mut vb) = (Decimal::ZERO, Decimal::ZERO, Decimal::ZERO);
    for (x, y) in &xy {
        cov += (x - ma) * (y - mb);
        va += (x - ma) * (x - ma);
        vb += (y - mb) * (y - mb);
    }
    Pair {
        corr: (va * vb).sqrt().filter(|d| !d.is_zero()).map(|d| (cov / d).round_dp(3)),
        beta: (!vb.is_zero()).then(|| (cov / vb).round_dp(3)),
    }
}

pub fn corr(net: Network, a: &str, b: &str) -> Option<Decimal> {
    if a == b {
        return Some(Decimal::ONE);
    }
    let (x, y) = (cached(net, a)?, cached(net, b)?);
    stats(&x, &y).corr
}

pub fn beta(net: Network, coin: &str) -> Option<Decimal> {
    if coin == BENCH {
        return Some(Decimal::ONE);
    }
    let (x, y) = (cached(net, coin)?, cached(net, BENCH)?);
    stats(&x, &y).beta
}

pub fn known(net: Network, coin: &str) -> bool {
    cached(net, coin).is_some()
}

pub async fn portfolio(hl: &Hyperliquid, uni: &UniverseService, snap: &AccountSnapshot, risk_of: impl Fn(&crate::types::Position) -> Option<Decimal>) -> PortfolioRisk {
    let net = hl.network();
    let mut coins: Vec<String> = snap.positions.iter().map(|p| p.coin.clone()).collect();
    coins.push(BENCH.to_string());
    warm(hl, &coins).await;
    let assets: Vec<RiskAsset> = snap
        .positions
        .iter()
        .map(|p| {
            let notional = if p.is_long { p.position_value } else { -p.position_value };
            let beta = beta(net, &p.coin);
            RiskAsset {
                market_id: p.market_id.clone(),
                coin: p.coin.clone(),
                display: uni.market(&p.market_id).map(|m| m.display).unwrap_or_else(|| p.coin.clone()),
                is_long: p.is_long,
                notional: notional.round_dp(2),
                beta,
                beta_usd: beta.map(|b| (b * notional).round_dp(2)),
                risk_usd: risk_of(p),
            }
        })
        .collect();
    let matrix = assets.iter().map(|a| assets.iter().map(|b| corr(net, &a.coin, &b.coin)).collect()).collect();
    let missing = assets.iter().filter(|a| !known(net, &a.coin)).map(|a| a.display.clone()).collect();
    PortfolioRisk {
        net_usd: assets.iter().map(|a| a.notional).sum(),
        gross_usd: assets.iter().map(|a| a.notional.abs()).sum(),
        beta_net_usd: assets.iter().filter_map(|a| a.beta_usd).sum(),
        matrix,
        missing,
        assets,
        days: DAYS as u32,
        benchmark: BENCH.into(),
    }
}
