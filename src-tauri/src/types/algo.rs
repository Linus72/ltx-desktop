use super::{Side, StopMode};
use crate::network::Network;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub enum AlgoKind {
    #[default]
    Twap,
    Iceberg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub enum AlgoStatus {
    #[default]
    Running,
    Waiting,
    Paused,
    Restart,
    Done,
    Cancelled,
    Failed,
}

impl AlgoStatus {
    pub fn open(self) -> bool {
        matches!(self, Self::Running | Self::Waiting | Self::Paused | Self::Restart)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Waiting => "waiting",
            Self::Paused => "paused",
            Self::Restart => "restart",
            Self::Done => "done",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AlgoParams {
    pub market_id: String,
    pub side: Side,
    pub kind: AlgoKind,
    #[ts(type = "string")]
    pub total: Decimal,
    #[ts(type = "string | null")]
    pub limit_px: Option<Decimal>,
    pub reduce_only: bool,
    #[ts(type = "string")]
    pub jitter_pct: Decimal,
    pub minutes: u32,
    pub slices: u32,
    #[ts(type = "string | null")]
    pub max_spread_bps: Option<Decimal>,
    #[ts(type = "string | null")]
    pub slippage_pct: Option<Decimal>,
    #[ts(type = "string | null")]
    pub visible: Option<Decimal>,
    pub alo: bool,
    #[ts(type = "string | null")]
    pub sl: Option<Decimal>,
    pub stop_mode: Option<StopMode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AlgoLog {
    #[ts(type = "number")]
    pub time: i64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AlgoOrder {
    #[ts(type = "number")]
    pub id: i64,
    pub net: Network,
    pub account: String,
    pub coin: String,
    pub display: String,
    pub params: AlgoParams,
    pub status: AlgoStatus,
    pub reason: Option<String>,
    #[ts(type = "string")]
    pub filled: Decimal,
    #[ts(type = "string | null")]
    pub avg_px: Option<Decimal>,
    pub slices_sent: u32,
    #[ts(type = "number")]
    pub next_at: i64,
    #[ts(type = "number | null")]
    pub clip_oid: Option<u64>,
    #[ts(type = "string | null")]
    pub clip_sz: Option<Decimal>,
    #[ts(type = "string")]
    pub clip_filled: Decimal,
    #[ts(type = "number | null")]
    pub clip_gone_at: Option<i64>,
    pub clip_cancelled: bool,
    #[ts(type = "number | null")]
    pub plan_id: Option<i64>,
    #[ts(type = "string")]
    pub protected_sz: Decimal,
    #[ts(type = "number")]
    pub last_fill_at: i64,
    pub errors: u32,
    #[ts(type = "number | null")]
    pub check_from: Option<i64>,
    #[ts(type = "number")]
    pub created: i64,
    #[ts(type = "number")]
    pub updated: i64,
    pub log: Vec<AlgoLog>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub enum PairKind {
    #[default]
    Pair,
    Carry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub enum PairRatio {
    #[default]
    Notional,
    Beta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub enum PairStatus {
    #[default]
    Opening,
    Open,
    Closing,
    Closed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PairDraft {
    pub kind: PairKind,
    pub a: String,
    pub b: String,
    pub long_a: bool,
    #[ts(type = "string")]
    pub notional: Decimal,
    pub ratio: PairRatio,
    #[ts(type = "string | null")]
    pub stop_pct_a: Option<Decimal>,
    #[ts(type = "string | null")]
    pub stop_pct_b: Option<Decimal>,
    pub stop_mode: Option<StopMode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PairLeg {
    pub market_id: String,
    pub coin: String,
    pub display: String,
    pub is_long: bool,
    #[ts(type = "string")]
    pub size: Decimal,
    #[ts(type = "string")]
    pub target: Decimal,
    #[ts(type = "string | null")]
    pub entry: Option<Decimal>,
    #[ts(type = "string | null")]
    pub stop_pct: Option<Decimal>,
    #[ts(type = "number | null")]
    pub plan_id: Option<i64>,
    pub perp: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Pair {
    #[ts(type = "number")]
    pub id: i64,
    pub net: Network,
    pub account: String,
    pub kind: PairKind,
    pub ratio: PairRatio,
    #[ts(type = "string | null")]
    pub beta: Option<Decimal>,
    pub a: PairLeg,
    pub b: PairLeg,
    pub stop_mode: Option<StopMode>,
    pub status: PairStatus,
    pub note: Option<String>,
    #[ts(type = "number")]
    pub created: i64,
    #[ts(type = "number")]
    pub updated: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PairView {
    pub pair: Pair,
    #[ts(type = "string | null")]
    pub pnl: Option<Decimal>,
    #[ts(type = "string | null")]
    pub a_pnl: Option<Decimal>,
    #[ts(type = "string | null")]
    pub b_pnl: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub struct PairQuote {
    #[ts(type = "string | null")]
    pub a_px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub b_px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub beta: Option<Decimal>,
    #[ts(type = "string | null")]
    pub corr: Option<Decimal>,
    #[ts(type = "string | null")]
    pub a_size: Option<Decimal>,
    #[ts(type = "string | null")]
    pub b_size: Option<Decimal>,
    #[ts(type = "string | null")]
    pub b_notional: Option<Decimal>,
    pub samples: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CarryMarket {
    pub perp_id: String,
    pub spot_id: String,
    pub coin: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub struct CarryQuote {
    #[ts(type = "string | null")]
    pub perp_mark: Option<Decimal>,
    #[ts(type = "string | null")]
    pub spot_mid: Option<Decimal>,
    #[ts(type = "string | null")]
    pub basis_pct: Option<Decimal>,
    #[ts(type = "string | null")]
    pub funding_apr: Option<Decimal>,
    #[ts(type = "string | null")]
    pub predicted_apr: Option<Decimal>,
    pub leverage: u32,
    #[ts(type = "string | null")]
    pub stop_suggest_pct: Option<Decimal>,
    #[ts(type = "string | null")]
    pub size: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub struct AlgoState {
    pub algos: Vec<AlgoOrder>,
    pub pairs: Vec<PairView>,
}
