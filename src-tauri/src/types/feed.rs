use super::{Candle, MarketCtx};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct BookLevel {
    #[ts(type = "string")]
    pub px: Decimal,
    #[ts(type = "string")]
    pub sz: Decimal,
    #[ts(type = "string")]
    pub cum: Decimal,
    #[ts(type = "number")]
    pub n: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BookView {
    pub bids: Vec<BookLevel>,
    pub asks: Vec<BookLevel>,
    #[ts(type = "string | null")]
    pub spread: Option<Decimal>,
    #[ts(type = "string | null")]
    pub spread_pct: Option<Decimal>,
    #[ts(type = "string | null")]
    pub mid: Option<Decimal>,
    #[ts(type = "string")]
    pub step: Decimal,
    #[ts(type = "number")]
    pub time: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    #[default]
    Buy,
    Sell,
}

impl Side {
    pub fn is_buy(self) -> bool {
        matches!(self, Side::Buy)
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TapeTrade {
    #[ts(type = "string")]
    pub px: Decimal,
    #[ts(type = "string")]
    pub sz: Decimal,
    pub side: Side,
    #[ts(type = "number")]
    pub time: i64,
    #[ts(type = "number")]
    pub tid: u64,
    #[ts(type = "string")]
    pub cvd: Decimal,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MarketBatch {
    pub book: Option<BookView>,
    pub trades: Vec<TapeTrade>,
    pub trades_reset: bool,
    pub candle: Option<Candle>,
    pub ctx: Option<MarketCtx>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CtxBatch {
    pub ctxs: Vec<(String, MarketCtx)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ConnStatus {
    Connected,
    Connecting,
    Disconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ConnIssue {
    Dns,
    Unreachable,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInfo {
    pub status: ConnStatus,
    #[ts(type = "number | null")]
    pub latency_ms: Option<u64>,
    pub network: crate::network::Network,
    pub stale: bool,
    #[ts(type = "number")]
    pub reconnects: u32,
    pub issue: Option<ConnIssue>,
}
