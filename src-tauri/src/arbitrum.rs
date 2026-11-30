use crate::tr;
use crate::error::{AppError, Result};
use crate::network::Network;
use serde_json::{json, Value};

pub struct Rpc {
    http: reqwest::Client,
    url: &'static str,
}

fn quantity(v: &Value) -> Result<u128> {
    let s = v.as_str().ok_or_else(|| AppError::Other(tr!("Arbitrum: unerwartete Antwort")))?;
    u128::from_str_radix(s.trim_start_matches("0x"), 16).map_err(|_| AppError::Other(tr!("Arbitrum: Zahl ungültig ({})", s)))
}

impl Rpc {
    pub fn new(net: Network, http: reqwest::Client) -> Self {
        let url = match net {
            Network::Mainnet => "https://arb1.arbitrum.io/rpc",
            Network::Testnet => "https://sepolia-rollup.arbitrum.io/rpc",
        };
        Self { http, url }
    }

    async fn call(&self, method: &str, params: Value) -> Result<Value> {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        let res: Value = self.http.post(self.url).json(&body).send().await?.json().await?;
        if let Some(e) = res.get("error") {
            let msg = e.get("message").and_then(|m| m.as_str()).unwrap_or(crate::i18n::text("unbekannter Fehler"));
            return Err(AppError::Other(format!("Arbitrum: {msg}")));
        }
        Ok(res.get("result").cloned().unwrap_or(Value::Null))
    }

    pub async fn chain_id(&self) -> Result<u64> {
        Ok(quantity(&self.call("eth_chainId", json!([])).await?)? as u64)
    }

    pub async fn nonce(&self, addr: &str) -> Result<u64> {
        Ok(quantity(&self.call("eth_getTransactionCount", json!([addr, "pending"])).await?)? as u64)
    }

    pub async fn eth_balance(&self, addr: &str) -> Result<u128> {
        quantity(&self.call("eth_getBalance", json!([addr, "latest"])).await?)
    }

    pub async fn token_balance(&self, token: &str, addr: &str) -> Result<u128> {
        let data = format!("0x70a08231{:0>64}", addr.trim_start_matches("0x").to_lowercase());
        let r = self.call("eth_call", json!([{ "to": token, "data": data }, "latest"])).await?;
        let h = r.as_str().unwrap_or("0x0").trim_start_matches("0x");
        let (high, low) = if h.len() > 32 { h.split_at(h.len() - 32) } else { ("", h) };
        if high.chars().any(|c| c != '0') {
            return Ok(u128::MAX);
        }
        u128::from_str_radix(if low.is_empty() { "0" } else { low }, 16).map_err(|_| AppError::Other(tr!("Arbitrum: Guthaben unlesbar")))
    }

    pub async fn base_fee(&self) -> Result<u128> {
        let b = self.call("eth_getBlockByNumber", json!(["latest", false])).await?;
        quantity(b.get("baseFeePerGas").unwrap_or(&Value::Null))
    }

    pub async fn priority_fee(&self) -> u128 {
        match self.call("eth_maxPriorityFeePerGas", json!([])).await {
            Ok(v) => quantity(&v).unwrap_or(0),
            Err(_) => 0,
        }
    }

    pub async fn estimate_gas(&self, from: &str, to: &str, data: &str) -> Result<u64> {
        Ok(quantity(&self.call("eth_estimateGas", json!([{ "from": from, "to": to, "data": data }])).await?)? as u64)
    }

    pub async fn send_raw(&self, raw_hex: &str) -> Result<String> {
        let r = self.call("eth_sendRawTransaction", json!([raw_hex])).await?;
        r.as_str().map(|s| s.to_string()).ok_or_else(|| AppError::Other(tr!("Arbitrum: keine Transaktions-ID")))
    }

    pub async fn receipt_status(&self, hash: &str) -> Result<Option<bool>> {
        let r = self.call("eth_getTransactionReceipt", json!([hash])).await?;
        if r.is_null() {
            return Ok(None);
        }
        Ok(Some(r.get("status").and_then(|s| s.as_str()) == Some("0x1")))
    }
}
