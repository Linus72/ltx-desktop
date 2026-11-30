use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum MarketKind {
    Perp,
    Spot,
    Outcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub enum MarginRule {
    #[default]
    Normal,
    NoCross,
    StrictIsolated,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MarginTier {
    #[ts(type = "string")]
    pub lower_bound: Decimal,
    pub max_leverage: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Market {
    pub id: String,
    pub kind: MarketKind,
    pub coin: String,
    pub display: String,
    pub base: String,
    pub quote: String,
    pub dex: String,
    pub asset_id: u32,
    pub sz_decimals: u32,
    pub px_decimals: u32,
    pub max_leverage: Option<u32>,
    pub margin_tiers: Vec<MarginTier>,
    pub margin_rule: MarginRule,
    pub delisted: bool,
    pub categories: Vec<String>,
    pub is_canonical: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StoredMarket {
    pub market: Market,
    #[ts(type = "number")]
    pub first_seen: i64,
    #[ts(type = "number")]
    pub last_seen: i64,
    pub delisted: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MarketEntry {
    #[serde(flatten)]
    pub market: Market,
    #[ts(type = "number")]
    pub first_seen: i64,
    pub is_new: bool,
    pub favorite: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Universe {
    pub markets: Vec<MarketEntry>,
    pub perp_dexs: Vec<PerpDexInfo>,
    pub categories: Vec<String>,
    #[ts(type = "number")]
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PerpDexInfo {
    pub name: String,
    pub full_name: String,
    pub index: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UniverseDiff {
    pub added: Vec<String>,
    pub delisted: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MarketCtx {
    #[ts(type = "string | null")]
    pub mark_px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub mid_px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub oracle_px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub prev_day_px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub day_ntl_vlm: Option<Decimal>,
    #[ts(type = "string | null")]
    pub day_base_vlm: Option<Decimal>,
    #[ts(type = "string | null")]
    pub open_interest: Option<Decimal>,
    #[ts(type = "string | null")]
    pub funding: Option<Decimal>,
    #[ts(type = "string | null")]
    pub premium: Option<Decimal>,
    #[ts(type = "string | null")]
    pub circulating_supply: Option<Decimal>,
    #[ts(type = "string | null")]
    pub change_pct: Option<Decimal>,
    #[ts(type = "string | null")]
    pub funding_pct: Option<Decimal>,
    #[ts(type = "string | null")]
    pub oi_usd: Option<Decimal>,
}

impl MarketCtx {
    pub fn finalize(&mut self) {
        self.change_pct = match (self.mark_px.or(self.mid_px), self.prev_day_px) {
            (Some(m), Some(p)) if !p.is_zero() => Some(((m - p) / p * Decimal::ONE_HUNDRED).round_dp(2)),
            _ => None,
        };
        self.funding_pct = self.funding.map(|f| (f * Decimal::ONE_HUNDRED).round_dp(6).normalize());
        self.oi_usd = match (self.open_interest, self.mark_px) {
            (Some(o), Some(m)) => Some((o * m).round_dp(0)),
            _ => None,
        };
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Candle {
    #[ts(type = "number")]
    pub t: i64,
    #[ts(type = "string")]
    pub o: Decimal,
    #[ts(type = "string")]
    pub h: Decimal,
    #[ts(type = "string")]
    pub l: Decimal,
    #[ts(type = "string")]
    pub c: Decimal,
    #[ts(type = "string")]
    pub v: Decimal,
    #[ts(type = "number")]
    pub n: i64,
}
