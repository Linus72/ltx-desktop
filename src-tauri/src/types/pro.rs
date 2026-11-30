use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct IndicatorSpec {
    pub id: String,
    pub kind: String,
    pub period: u32,
    pub period2: Option<u32>,
    pub period3: Option<u32>,
    #[ts(type = "string | null")]
    pub mult: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, TS)]
pub struct IndicatorLine {
    pub name: String,
    #[ts(type = "Array<[number, string]>")]
    pub points: Vec<(i64, Decimal)>,
}

#[derive(Debug, Clone, Serialize, TS)]
pub struct IndicatorOut {
    pub id: String,
    pub pane: String,
    pub lines: Vec<IndicatorLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    #[ts(type = "number")]
    #[serde(default)]
    pub id: i64,
    pub market_id: String,
    pub above: bool,
    #[ts(type = "string")]
    pub price: Decimal,
    #[serde(default)]
    pub note: String,
    #[ts(type = "number")]
    #[serde(default)]
    pub created_at: i64,
    #[ts(type = "number | null")]
    #[serde(default)]
    pub triggered_at: Option<i64>,
    #[serde(default = "yes")]
    pub active: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TwapView {
    #[ts(type = "number")]
    pub twap_id: u64,
    pub market_id: String,
    pub coin: String,
    pub is_buy: bool,
    #[ts(type = "string")]
    pub sz: Decimal,
    #[ts(type = "string")]
    pub executed_sz: Decimal,
    #[ts(type = "string")]
    pub executed_ntl: Decimal,
    pub minutes: u32,
    pub reduce_only: bool,
    pub randomize: bool,
    #[ts(type = "number")]
    pub started: i64,
}
