use rust_decimal::Decimal;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PortfolioPeriod {
    pub name: String,
    #[ts(type = "Array<[number, string]>")]
    pub account_value: Vec<(i64, Decimal)>,
    #[ts(type = "Array<[number, string]>")]
    pub pnl: Vec<(i64, Decimal)>,
    #[ts(type = "string")]
    pub volume: Decimal,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LedgerEntry {
    #[ts(type = "number")]
    pub time: i64,
    pub hash: String,
    pub kind: String,
    #[ts(type = "string | null")]
    pub usdc: Option<Decimal>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VenueRate {
    pub venue: String,
    #[ts(type = "string")]
    pub rate: Decimal,
    #[ts(type = "number | null")]
    pub next_time: Option<i64>,
    #[ts(type = "string")]
    pub apr_pct: Decimal,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FundingRow {
    pub market_id: String,
    pub coin: String,
    #[ts(type = "string | null")]
    pub current: Option<Decimal>,
    #[ts(type = "string | null")]
    pub current_apr_pct: Option<Decimal>,
    pub venues: Vec<VenueRate>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FundingPoint {
    #[ts(type = "number")]
    pub time: i64,
    #[ts(type = "string")]
    pub rate: Decimal,
    #[ts(type = "string")]
    pub premium: Decimal,
    #[ts(type = "string")]
    pub apr_pct: Decimal,
}
