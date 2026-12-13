use parking_lot::Mutex;
use serde_json::Value;
use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, OnceLock};
use std::time::{Duration, Instant};

const PROVIDERS: [&str; 2] = ["https://1.1.1.1/dns-query", "https://1.0.0.1/dns-query"];
const SYSTEM_TIMEOUT: Duration = Duration::from_secs(4);

static ENABLED: AtomicBool = AtomicBool::new(false);
type Cache = HashMap<String, (Vec<IpAddr>, Instant)>;

static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::SeqCst);
    if !on {
        CACHE.lock().clear();
    }
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::SeqCst)
}

pub async fn resolve(host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
    let on = enabled();
    if on {
        if let Some(ips) = cached(host) {
            return Ok(with_port(ips, port));
        }
    }
    let err = match tokio::time::timeout(SYSTEM_TIMEOUT, tokio::net::lookup_host((host, port))).await {
        Ok(Ok(addrs)) => {
            let found: Vec<SocketAddr> = addrs.collect();
            if !found.is_empty() {
                return Ok(found);
            }
            io::Error::new(io::ErrorKind::NotFound, crate::tr!("{}: keine Adresse", host))
        }
        Ok(Err(e)) => e,
        Err(_) => io::Error::new(io::ErrorKind::TimedOut, crate::tr!("{}: DNS-Zeitüberschreitung", host)),
    };
    if !on {
        return Err(err);
    }
    let ips = doh(host).await?;
    tracing::info!(host, "Adresse über DNS über HTTPS aufgelöst");
    Ok(with_port(ips, port))
}

fn with_port(ips: Vec<IpAddr>, port: u16) -> Vec<SocketAddr> {
    ips.into_iter().map(|ip| SocketAddr::new(ip, port)).collect()
}

fn cached(host: &str) -> Option<Vec<IpAddr>> {
    let c = CACHE.lock();
    c.get(host).filter(|(_, until)| Instant::now() < *until).map(|(ips, _)| ips.clone())
}

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .use_rustls_tls()
            .https_only(true)
            .timeout(Duration::from_secs(5))
            .user_agent(concat!("LTX/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("DoH-Client")
    })
}

async fn doh(host: &str) -> io::Result<Vec<IpAddr>> {
    let mut last = crate::tr!("keine Antwort");
    for provider in PROVIDERS {
        for kind in [1u64, 28] {
            match query(provider, host, kind).await {
                Ok((ips, ttl)) if !ips.is_empty() => {
                    let keep = Duration::from_secs(ttl.clamp(60, 600));
                    CACHE.lock().insert(host.to_string(), (ips.clone(), Instant::now() + keep));
                    return Ok(ips);
                }
                Ok(_) => {}
                Err(e) => last = e,
            }
        }
    }
    Err(io::Error::new(io::ErrorKind::NotFound, crate::tr!("{}: auch über DNS über HTTPS nicht auflösbar ({})", host, last)))
}

async fn query(provider: &str, host: &str, kind: u64) -> Result<(Vec<IpAddr>, u64), String> {
    let url = format!("{provider}?name={host}&type={kind}");
    let res = client().get(url).header("accept", "application/dns-json").send().await.map_err(|e| e.to_string())?;
    let body: Value = res.error_for_status().map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
    let mut ips = Vec::new();
    let mut ttl = u64::MAX;
    for a in body.get("Answer").and_then(|a| a.as_array()).into_iter().flatten() {
        if a.get("type").and_then(|t| t.as_u64()) != Some(kind) {
            continue;
        }
        if let Some(ip) = a.get("data").and_then(|d| d.as_str()).and_then(|d| d.parse::<IpAddr>().ok()) {
            ips.push(ip);
            ttl = ttl.min(a.get("TTL").and_then(|t| t.as_u64()).unwrap_or(60));
        }
    }
    Ok((ips, if ttl == u64::MAX { 60 } else { ttl }))
}

pub struct Resolver;

impl reqwest::dns::Resolve for Resolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            let addrs = resolve(&host, 0).await.map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync>)?;
            Ok(Box::new(addrs.into_iter()) as reqwest::dns::Addrs)
        })
    }
}
