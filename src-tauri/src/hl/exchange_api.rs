use crate::tr;
use super::signing::Sig;
use crate::error::{AppError, Result};
use crate::network::Network;
use serde_json::{json, Value};

pub struct ExchangeApi {
    http: reqwest::Client,
    url: String,
}

impl ExchangeApi {
    pub fn new(net: Network, http: reqwest::Client) -> Self {
        Self { http, url: net.exchange_url() }
    }

    fn body(action: &Value, nonce: u64, sig: &Sig, vault: Option<&str>, expires_after: Option<u64>) -> Value {
        let mut body = json!({ "action": action, "nonce": nonce, "signature": sig });
        body["vaultAddress"] = vault.map(|v| json!(v)).unwrap_or(Value::Null);
        body["expiresAfter"] = expires_after.map(|e| json!(e)).unwrap_or(Value::Null);
        body
    }

    pub async fn post(
        &self,
        action: &Value,
        nonce: u64,
        sig: &Sig,
        vault: Option<&str>,
        expires_after: Option<u64>,
    ) -> Result<Value> {
        self.send_http(&Self::body(action, nonce, sig, vault, expires_after)).await
    }

    pub async fn post_fast(
        &self,
        ws: &super::ws::WsManager,
        action: &Value,
        nonce: u64,
        sig: &Sig,
        vault: Option<&str>,
    ) -> Result<(Value, bool)> {
        let body = Self::body(action, nonce, sig, vault, None);
        if ws.is_connected() {
            let req = json!({ "type": "action", "payload": body });
            match ws.post_timeout(req, std::time::Duration::from_secs(4)).await {
                Some(resp) => return Self::parse_ws(resp).map(|v| (v, true)),
                None => {
                    tracing::warn!("Keine Antwort über WebSocket, sende identisch per HTTPS");
                    return match self.send_http(&body).await {
                        Err(AppError::Exchange(m)) if m.to_lowercase().contains("nonce") => Err(AppError::Exchange(
                            tr!("Status unklar: Die Aktion wurde vermutlich bereits über den WebSocket verarbeitet. Bitte offene Orders prüfen."),
                        )),
                        r => r.map(|v| (v, false)),
                    };
                }
            }
        }
        self.send_http(&body).await.map(|v| (v, false))
    }

    fn parse_ws(resp: Value) -> Result<Value> {
        let payload = resp.get("payload").cloned().unwrap_or(Value::Null);
        if resp.get("type").and_then(|t| t.as_str()) == Some("error") {
            return Err(AppError::Exchange(humanize(payload.as_str().unwrap_or(crate::i18n::text("Unbekannter Fehler")))));
        }
        match payload.get("status").and_then(|s| s.as_str()) {
            Some("ok") => Ok(payload.get("response").cloned().unwrap_or(Value::Null)),
            _ => Err(AppError::Exchange(humanize(
                payload.get("response").and_then(|r| r.as_str()).unwrap_or(&payload.to_string()),
            ))),
        }
    }

    async fn send_http(&self, body: &Value) -> Result<Value> {
        let res = self.http.post(&self.url).json(body).send().await?;
        let status = res.status();
        if status.as_u16() == 429 {
            return Err(AppError::RateLimited);
        }
        let text = res.text().await?;
        let v: Value = serde_json::from_str(&text)
            .map_err(|_| AppError::Exchange(format!("{status}: {}", text.chars().take(200).collect::<String>())))?;
        match v.get("status").and_then(|s| s.as_str()) {
            Some("ok") => Ok(v.get("response").cloned().unwrap_or(Value::Null)),
            _ => Err(AppError::Exchange(humanize(
                v.get("response").and_then(|r| r.as_str()).unwrap_or(&text),
            ))),
        }
    }
}

pub fn humanize(msg: &str) -> String {
    let m = msg.to_lowercase();
    let hint = if m.contains("insufficient margin") || m.contains("perpmargin") {
        tr!("Nicht genug Margin für diese Order.")
    } else if m.contains("reduce only") || m.contains("reduceonly") {
        tr!("Reduce-only: Die Order würde die Position vergrößern oder es gibt keine Position.")
    } else if m.contains("tick") {
        tr!("Preis passt nicht zur Tick-Größe.")
    } else if m.contains("minimum value") || m.contains("mintradentl") {
        tr!("Order unter dem Mindestwert von 10 USD.")
    } else if m.contains("post only") || m.contains("alo") {
        tr!("Post-only-Order hätte sofort ausgeführt.")
    } else if m.contains("could not immediately match") || m.contains("ioc") {
        tr!("Keine sofortige Ausführung möglich (IOC/Market ohne Liquidität).")
    } else if m.contains("does not exist") && m.contains("user") || m.contains("must deposit") {
        tr!("Diese Adresse hat auf Hyperliquid noch kein Guthaben. Zuerst mindestens 5 USDC einzahlen, dann erneut verbinden.")
    } else if m.contains("nonce") {
        tr!("Nonce ungültig. Systemzeit prüfen.")
    } else if m.contains("open interest") {
        tr!("Open-Interest-Grenze des Markts erreicht.")
    } else if m.contains("leverage") {
        tr!("Hebel nicht zulässig.")
    } else if m.contains("api wallet") || m.contains("agent") {
        tr!("API-Wallet nicht (mehr) freigegeben.")
    } else {
        String::new()
    };
    if hint.is_empty() {
        msg.to_string()
    } else {
        format!("{hint} ({msg})")
    }
}
