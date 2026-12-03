use super::ratelimit::RateLimiter;
use crate::error::{AppError, Result};
use crate::network::Network;
use serde_json::{json, Value};

pub struct InfoClient {
    http: reqwest::Client,
    url: String,
    limiter: RateLimiter,
}

pub fn weight(ty: &str) -> u32 {
    match ty {
        "l2Book" | "allMids" | "clearinghouseState" | "orderStatus" | "spotClearinghouseState" | "exchangeStatus" => 2,
        "userRole" => 60,
        _ => 20,
    }
}

impl InfoClient {
    pub fn new(net: Network) -> Self {
        let http = reqwest::Client::builder()
            .use_rustls_tls()
            .https_only(true)
            .dns_resolver(std::sync::Arc::new(crate::dns::Resolver))
            .timeout(std::time::Duration::from_secs(15))
            .pool_idle_timeout(std::time::Duration::from_secs(90))
            .user_agent(concat!("LTX/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("HTTP-Client");
        Self { http, url: net.info_url(), limiter: RateLimiter::new(1000) }
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    pub async fn post(&self, body: Value, extra: u32) -> Result<Value> {
        let ty = body.get("type").and_then(|t| t.as_str()).unwrap_or("");
        self.limiter.acquire(weight(ty) + extra).await;
        let res = self.http.post(&self.url).json(&body).send().await?;
        let status = res.status();
        if status.as_u16() == 429 {
            return Err(AppError::RateLimited);
        }
        let text = res.text().await?;
        if !status.is_success() {
            return Err(AppError::Exchange(format!("{status}: {}", text.chars().take(200).collect::<String>())));
        }
        Ok(serde_json::from_str(&text)?)
    }

    pub async fn info(&self, ty: &str) -> Result<Value> {
        self.post(json!({ "type": ty }), 0).await
    }
}
