use super::MarketKind;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ScreenerRow {
    pub market_id: String,
    pub coin: String,
    pub display: String,
    pub kind: MarketKind,
    pub dex: String,
    #[ts(type = "string | null")]
    pub px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub chg5m: Option<Decimal>,
    #[ts(type = "string | null")]
    pub chg1h: Option<Decimal>,
    #[ts(type = "string | null")]
    pub chg24h: Option<Decimal>,
    #[ts(type = "string | null")]
    pub vol24h: Option<Decimal>,
    #[ts(type = "string | null")]
    pub rel_vol: Option<Decimal>,
    #[ts(type = "string | null")]
    pub funding: Option<Decimal>,
    #[ts(type = "string | null")]
    pub funding_pred: Option<Decimal>,
    #[ts(type = "string | null")]
    pub oi_usd: Option<Decimal>,
    #[ts(type = "string | null")]
    pub oi_chg1h: Option<Decimal>,
    #[ts(type = "string | null")]
    pub dist_high_pct: Option<Decimal>,
    #[ts(type = "string | null")]
    pub dist_low_pct: Option<Decimal>,
    #[ts(type = "string | null")]
    pub mark_oracle_pct: Option<Decimal>,
    pub max_lev: Option<u32>,
    pub is_new: bool,
    pub breakout: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ScreenerCol {
    Px,
    Chg5m,
    Chg1h,
    Chg24h,
    Vol24h,
    RelVol,
    Funding,
    FundingAbs,
    FundingPred,
    OiUsd,
    OiChg1h,
    DistHighPct,
    DistLowPct,
    MarkOraclePct,
    MaxLev,
    New,
    Breakout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CmpOp {
    Gt,
    Gte,
    Lt,
    Lte,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ScreenerCond {
    pub col: ScreenerCol,
    pub op: CmpOp,
    #[ts(type = "string")]
    pub value: Decimal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ScreenerFilter {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub conds: Vec<ScreenerCond>,
    pub alarm: bool,
    pub builtin: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FilterHits {
    #[ts(type = "number")]
    pub id: i64,
    pub markets: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ScreenerBatch {
    pub full: bool,
    pub rows: Vec<ScreenerRow>,
    pub removed: Vec<String>,
    pub hits: Vec<FilterHits>,
    pub candles_loaded: u32,
    pub markets: u32,
}
