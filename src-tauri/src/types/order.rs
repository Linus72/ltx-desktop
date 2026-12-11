use super::Side;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum OrderKind {
    Market,
    Limit,
    StopMarket,
    StopLimit,
    TakeMarket,
    TakeLimit,
    Scale,
    Twap,
}

impl OrderKind {
    pub fn is_trigger(self) -> bool {
        matches!(self, Self::StopMarket | Self::StopLimit | Self::TakeMarket | Self::TakeLimit)
    }
    pub fn has_limit_px(self) -> bool {
        matches!(self, Self::Limit | Self::StopLimit | Self::TakeLimit)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
pub enum Tif {
    #[default]
    Gtc,
    Ioc,
    Alo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "lowercase")]
pub enum SizeUnit {
    #[default]
    Base,
    Quote,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ScaleParams {
    #[ts(type = "string")]
    pub start_px: Decimal,
    #[ts(type = "string")]
    pub end_px: Decimal,
    pub count: u32,
    #[ts(type = "string")]
    pub skew: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TwapParams {
    pub minutes: u32,
    pub randomize: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OrderDraft {
    pub market_id: String,
    pub side: Side,
    pub kind: OrderKind,
    #[serde(default)]
    pub tif: Tif,
    #[ts(type = "string | null")]
    pub px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub trigger_px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub size: Option<Decimal>,
    #[serde(default)]
    pub size_unit: SizeUnit,
    #[ts(type = "string | null")]
    pub size_pct: Option<Decimal>,
    #[serde(default)]
    pub reduce_only: bool,
    #[ts(type = "string | null")]
    pub tp: Option<Decimal>,
    #[ts(type = "string | null")]
    pub sl: Option<Decimal>,
    #[serde(default)]
    #[ts(optional)]
    pub tps: Option<Vec<TpLevel>>,
    pub scale: Option<ScaleParams>,
    pub twap: Option<TwapParams>,
    #[serde(default)]
    #[ts(optional)]
    pub setup: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub stop_mode: Option<super::StopMode>,
    #[serde(default)]
    #[ts(optional)]
    pub auto: Option<super::Automation>,
    #[serde(default)]
    #[ts(optional)]
    pub targets: Option<Vec<super::DraftTarget>>,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OrderPreview {
    #[ts(type = "string | null")]
    pub px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub trigger_px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub sz: Option<Decimal>,
    #[ts(type = "string | null")]
    pub notional: Option<Decimal>,
    #[ts(type = "string | null")]
    pub tp: Option<Decimal>,
    #[ts(type = "string | null")]
    pub sl: Option<Decimal>,
    #[ts(type = "string | null")]
    pub tp_pnl: Option<Decimal>,
    #[ts(type = "string | null")]
    pub tp_roe: Option<Decimal>,
    #[ts(type = "string | null")]
    pub sl_pnl: Option<Decimal>,
    #[ts(type = "string | null")]
    pub sl_roe: Option<Decimal>,
    #[ts(type = "string | null")]
    pub reward_risk: Option<Decimal>,
    pub tp_levels: Vec<TpLevelPreview>,
    #[ts(type = "string | null")]
    pub margin: Option<Decimal>,
    #[ts(type = "string | null")]
    pub liq_px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub fee: Option<Decimal>,
    #[ts(type = "string | null")]
    pub est_px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub slippage_pct: Option<Decimal>,
    pub legs: Vec<PreviewLeg>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    #[ts(type = "string")]
    pub tick: Decimal,
    #[ts(type = "string")]
    pub lot: Decimal,
    pub stop_mode: super::StopMode,
    #[ts(type = "string | null")]
    pub emergency_px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub emergency_loss_usd: Option<Decimal>,
    #[ts(type = "string | null")]
    pub emergency_r: Option<Decimal>,
    #[ts(type = "string | null")]
    pub liq_gap_pct: Option<Decimal>,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TpslPreview {
    #[ts(type = "string | null")]
    pub tp: Option<Decimal>,
    #[ts(type = "string | null")]
    pub sl: Option<Decimal>,
    #[ts(type = "string | null")]
    pub tp_pnl: Option<Decimal>,
    #[ts(type = "string | null")]
    pub tp_roe: Option<Decimal>,
    #[ts(type = "string | null")]
    pub sl_pnl: Option<Decimal>,
    #[ts(type = "string | null")]
    pub sl_roe: Option<Decimal>,
    #[ts(type = "string | null")]
    pub reward_risk: Option<Decimal>,
    pub tp_levels: Vec<TpLevelPreview>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ClosePreview {
    #[ts(type = "string")]
    pub size: Decimal,
    #[ts(type = "string")]
    pub remaining: Decimal,
    #[ts(type = "string | null")]
    pub px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub notional: Option<Decimal>,
    #[ts(type = "string | null")]
    pub pnl: Option<Decimal>,
    #[ts(type = "string | null")]
    pub roe: Option<Decimal>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TpLevel {
    #[ts(type = "string")]
    pub px: Decimal,
    #[ts(type = "string")]
    pub pct: Decimal,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TpLevelPreview {
    #[ts(type = "string")]
    pub px: Decimal,
    #[ts(type = "string")]
    pub pct: Decimal,
    #[ts(type = "string")]
    pub sz: Decimal,
    #[ts(type = "string | null")]
    pub pnl: Option<Decimal>,
    #[ts(type = "string | null")]
    pub roe: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, TS)]
pub struct PreviewLeg {
    #[ts(type = "string")]
    pub px: Decimal,
    #[ts(type = "string")]
    pub sz: Decimal,
}
