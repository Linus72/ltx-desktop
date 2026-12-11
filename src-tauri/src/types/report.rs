use rust_decimal::Decimal;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExecFillRow {
    #[ts(type = "number")]
    pub tid: u64,
    #[ts(type = "number")]
    pub time: i64,
    #[ts(type = "number")]
    pub oid: u64,
    pub market_id: Option<String>,
    pub coin: String,
    pub kind: String,
    pub is_buy: bool,
    #[ts(type = "string")]
    pub px: Decimal,
    #[ts(type = "string")]
    pub sz: Decimal,
    #[ts(type = "string")]
    pub notional: Decimal,
    pub maker: bool,
    #[ts(type = "string")]
    pub fee_usd: Decimal,
    #[ts(type = "string | null")]
    pub reference: Option<Decimal>,
    #[ts(type = "string | null")]
    pub spread_bps: Option<Decimal>,
    #[ts(type = "string | null")]
    pub slip_bps: Option<Decimal>,
    #[ts(type = "string | null")]
    pub slip_usd: Option<Decimal>,
    #[ts(type = "number | null")]
    pub delay_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub struct ExecBucket {
    pub key: String,
    pub label: String,
    pub fills: u32,
    #[ts(type = "string")]
    pub notional: Decimal,
    #[ts(type = "string")]
    pub fees: Decimal,
    #[ts(type = "string | null")]
    pub funding: Option<Decimal>,
    #[ts(type = "string")]
    pub slip_usd: Decimal,
    #[ts(type = "string | null")]
    pub slip_bps: Option<Decimal>,
    #[ts(type = "string | null")]
    pub maker_pct: Option<Decimal>,
    #[ts(type = "number | null")]
    pub delay_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub struct ExecReport {
    pub month: String,
    #[ts(type = "number")]
    pub from: i64,
    #[ts(type = "number")]
    pub to: i64,
    pub total: ExecBucket,
    pub by_market: Vec<ExecBucket>,
    pub by_kind: Vec<ExecBucket>,
    pub by_hour: Vec<ExecBucket>,
    pub fills: Vec<ExecFillRow>,
    pub fills_total: u32,
    pub funding_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RiskAsset {
    pub market_id: String,
    pub coin: String,
    pub display: String,
    pub is_long: bool,
    #[ts(type = "string")]
    pub notional: Decimal,
    #[ts(type = "string | null")]
    pub beta: Option<Decimal>,
    #[ts(type = "string | null")]
    pub beta_usd: Option<Decimal>,
    #[ts(type = "string | null")]
    pub risk_usd: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub struct PortfolioRisk {
    pub assets: Vec<RiskAsset>,
    #[ts(type = "Array<Array<string | null>>")]
    pub matrix: Vec<Vec<Option<Decimal>>>,
    #[ts(type = "string")]
    pub net_usd: Decimal,
    #[ts(type = "string")]
    pub gross_usd: Decimal,
    #[ts(type = "string")]
    pub beta_net_usd: Decimal,
    pub missing: Vec<String>,
    pub days: u32,
    pub benchmark: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub struct TaxExport {
    pub path: String,
    pub fills: u32,
    pub fundings: u32,
    pub transfers: u32,
    pub notes: Vec<String>,
}
