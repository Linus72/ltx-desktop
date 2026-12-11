use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ExchangeSession {
    pub name: String,
    pub tz: String,
    pub days: Vec<u8>,
    pub open: String,
    pub close: String,
    pub holidays: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SessionsFile {
    pub sessions: Vec<ExchangeSession>,
    pub markets: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub struct MarketHours {
    pub market_id: String,
    pub session: Option<String>,
    pub open: Option<bool>,
    #[ts(type = "number | null")]
    pub next_open: Option<i64>,
    #[ts(type = "number | null")]
    pub next_close: Option<i64>,
    pub weekend_gap: bool,
    #[ts(type = "number | null")]
    pub gap_from: Option<i64>,
    #[ts(type = "number | null")]
    pub gap_until: Option<i64>,
    #[ts(type = "string | null")]
    pub mark_oracle_pct: Option<Decimal>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub enum EventKind {
    Earnings,
    Cpi,
    Fomc,
    #[default]
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CalendarEvent {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number")]
    pub time: i64,
    pub title: String,
    pub kind: EventKind,
    pub markets: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub added: u32,
    pub skipped: u32,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OutcomeSide {
    pub name: String,
    pub coin: String,
    #[ts(type = "string | null")]
    pub px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub prob_pct: Option<Decimal>,
    pub derived: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OutcomeRow {
    #[ts(type = "number")]
    pub outcome: u64,
    pub title: String,
    pub venue: String,
    pub quote: String,
    #[ts(type = "number | null")]
    pub expiry: Option<i64>,
    pub sides: Vec<OutcomeSide>,
    #[ts(type = "string | null")]
    pub volume: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OutcomePosition {
    pub token: String,
    #[ts(type = "number")]
    pub outcome: u64,
    pub side: u8,
    pub title: String,
    pub side_name: String,
    #[ts(type = "string")]
    pub size: Decimal,
    #[ts(type = "string | null")]
    pub px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub value: Option<Decimal>,
    #[ts(type = "string | null")]
    pub cost: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub struct OutcomeBook {
    pub rows: Vec<OutcomeRow>,
    pub positions: Vec<OutcomePosition>,
    pub trading_locked: bool,
    pub note: String,
}
