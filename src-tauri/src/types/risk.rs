use crate::tr;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Candle;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RiskRules {
    pub fixed_risk: bool,
    #[ts(type = "string")]
    pub risk_usd: Decimal,
    pub require_stop: bool,
    pub daily_loss: bool,
    pub daily_loss_in_r: bool,
    #[ts(type = "string")]
    pub daily_loss_limit: Decimal,
    pub max_trades: bool,
    pub max_trades_per_day: u32,
    pub loss_streak: bool,
    pub loss_streak_max: u32,
    pub loss_streak_pause_min: u32,
    pub max_lev: bool,
    pub max_leverage: u32,
    pub hours: bool,
    pub hours_start: String,
    pub hours_end: String,
    pub weekdays: Vec<u8>,
    pub tilt: bool,
    pub tilt_pause: bool,
    pub tilt_pause_min: u32,
    pub checklist_on: bool,
    pub checklist: Vec<String>,
    pub day_start_hour: u8,
    pub change_lock: bool,
    pub news_lock: bool,
    pub news_before_min: u32,
    pub news_after_min: u32,
    pub news_block: bool,
    pub corr_risk: bool,
    #[ts(type = "string")]
    pub corr_threshold: Decimal,
    #[ts(type = "string")]
    pub corr_max_r: Decimal,
    pub corr_block: bool,
}

impl Default for RiskRules {
    fn default() -> Self {
        Self {
            fixed_risk: false,
            risk_usd: dec!(10),
            require_stop: false,
            daily_loss: false,
            daily_loss_in_r: true,
            daily_loss_limit: dec!(3),
            max_trades: false,
            max_trades_per_day: 6,
            loss_streak: false,
            loss_streak_max: 3,
            loss_streak_pause_min: 60,
            max_lev: false,
            max_leverage: 10,
            hours: false,
            hours_start: "08:00".into(),
            hours_end: "22:00".into(),
            weekdays: vec![1, 2, 3, 4, 5, 6, 7],
            tilt: false,
            tilt_pause: false,
            tilt_pause_min: 15,
            checklist_on: false,
            checklist: vec![
                tr!("Trend auf dem höheren Zeitrahmen geprüft"),
                tr!("Stop an einer logischen Marke"),
                tr!("Chance zu Risiko mindestens 2"),
                tr!("Keine wichtigen Termine in den nächsten 30 Minuten"),
            ],
            day_start_hour: 0,
            change_lock: false,
            news_lock: false,
            news_before_min: 15,
            news_after_min: 15,
            news_block: true,
            corr_risk: false,
            corr_threshold: Decimal::new(7, 1),
            corr_max_r: Decimal::from(3),
            corr_block: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PendingRules {
    pub rules: RiskRules,
    #[ts(type = "number")]
    pub requested_at: i64,
    #[ts(type = "number")]
    pub effective_at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RulesState {
    pub active: RiskRules,
    pub pending: Option<PendingRules>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RiskLock {
    pub kind: String,
    pub reason: String,
    #[ts(type = "number")]
    pub since: i64,
    #[ts(type = "number")]
    pub until: i64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistItem {
    pub text: String,
    pub checked: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RiskStatus {
    pub rules: RiskRules,
    pub pending: Option<PendingRules>,
    pub lock: Option<RiskLock>,
    pub day_key: String,
    #[ts(type = "number")]
    pub day_ends_at: i64,
    #[ts(type = "string")]
    pub realized_usd: Decimal,
    #[ts(type = "string | null")]
    pub realized_r: Option<Decimal>,
    #[ts(type = "string")]
    pub open_risk_usd: Decimal,
    #[ts(type = "string")]
    pub loss_used: Decimal,
    #[ts(type = "string | null")]
    pub loss_limit: Option<Decimal>,
    pub loss_unit: String,
    pub trades_today: u32,
    pub max_trades: Option<u32>,
    pub loss_streak: u32,
    pub streak_max: Option<u32>,
    pub checklist: Vec<ChecklistItem>,
    pub checklist_ready: bool,
    pub in_hours: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SizeCalc {
    #[ts(type = "string | null")]
    pub size: Option<Decimal>,
    #[ts(type = "string | null")]
    pub notional: Option<Decimal>,
    #[ts(type = "string")]
    pub risk_usd: Decimal,
    #[ts(type = "string | null")]
    pub entry: Option<Decimal>,
    #[ts(type = "string | null")]
    pub distance_pct: Option<Decimal>,
    #[ts(type = "string | null")]
    pub rr: Option<Decimal>,
    #[ts(type = "string | null")]
    pub margin: Option<Decimal>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct JournalTrade {
    #[ts(type = "number")]
    pub id: i64,
    pub market_id: String,
    pub coin: String,
    pub is_long: bool,
    #[ts(type = "string")]
    pub size: Decimal,
    #[ts(type = "string")]
    pub entry_px: Decimal,
    #[ts(type = "string | null")]
    pub exit_px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub stop_px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub target_px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub risk_usd: Option<Decimal>,
    #[ts(type = "string | null")]
    pub pnl_usd: Option<Decimal>,
    #[ts(type = "string | null")]
    pub r: Option<Decimal>,
    #[ts(type = "string")]
    pub fees: Decimal,
    #[ts(type = "string")]
    pub funding: Decimal,
    #[ts(type = "number")]
    pub opened_at: i64,
    #[ts(type = "number | null")]
    pub closed_at: Option<i64>,
    #[ts(type = "string")]
    pub mae_usd: Decimal,
    #[ts(type = "string")]
    pub mfe_usd: Decimal,
    pub setup: Option<String>,
    pub note: String,
    pub open: bool,
    pub exit_reason: Option<String>,
    pub tilt: Vec<String>,
    pub has_entry_snap: bool,
    pub has_exit_snap: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TradeSnapshot {
    pub interval: String,
    pub candles: Vec<Candle>,
    #[ts(type = "string | null")]
    pub entry: Option<Decimal>,
    #[ts(type = "string | null")]
    pub stop: Option<Decimal>,
    #[ts(type = "string | null")]
    pub target: Option<Decimal>,
    #[ts(type = "string | null")]
    pub exit: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EquityPoint {
    #[ts(type = "number")]
    pub time: i64,
    #[ts(type = "string")]
    pub r: Decimal,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HeatCell {
    pub weekday: u8,
    pub block: u8,
    pub count: u32,
    #[ts(type = "string | null")]
    pub exp_r: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SetupRow {
    pub setup: String,
    pub count: u32,
    #[ts(type = "string")]
    pub win_rate: Decimal,
    #[ts(type = "string | null")]
    pub exp_r: Option<Decimal>,
    #[ts(type = "string")]
    pub total_r: Decimal,
    #[ts(type = "string")]
    pub total_usd: Decimal,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct JournalStats {
    pub range: String,
    #[ts(type = "number")]
    pub from: i64,
    #[ts(type = "number")]
    pub to: i64,
    pub count: u32,
    pub with_r: u32,
    pub wins: u32,
    pub losses: u32,
    #[ts(type = "string")]
    pub win_rate: Decimal,
    #[ts(type = "string | null")]
    pub avg_win_r: Option<Decimal>,
    #[ts(type = "string | null")]
    pub avg_loss_r: Option<Decimal>,
    #[ts(type = "string | null")]
    pub expectancy_r: Option<Decimal>,
    #[ts(type = "string")]
    pub total_r: Decimal,
    #[ts(type = "string")]
    pub total_usd: Decimal,
    #[ts(type = "string")]
    pub max_dd_r: Decimal,
    pub equity: Vec<EquityPoint>,
    pub heat: Vec<HeatCell>,
    pub setups: Vec<SetupRow>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TradeIntent {
    pub stop: Option<Decimal>,
    pub target: Option<Decimal>,
    pub risk_usd: Option<Decimal>,
    pub setup: Option<String>,
    pub tilt: Vec<String>,
    pub time: i64,
}
