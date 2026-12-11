use crate::network::Network;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub enum StopMode {
    #[default]
    Exchange,
    Stealth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub enum TriggerSource {
    #[default]
    Mark,
    Mid,
    Last,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub enum PlanState {
    #[default]
    Pending,
    Active,
    Triggered,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlanTarget {
    #[ts(type = "string")]
    pub px: Decimal,
    #[ts(type = "string")]
    pub pct: Decimal,
    pub done: bool,
    #[serde(default)]
    #[ts(type = "number | null")]
    pub oid: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlanEvent {
    #[ts(type = "number")]
    pub time: i64,
    pub kind: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub enum TrailKind {
    #[default]
    Off,
    Pct,
    Atr,
    Swing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PartialExit {
    #[ts(type = "string")]
    pub at_r: Decimal,
    #[ts(type = "string")]
    pub pct: Decimal,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Automation {
    pub breakeven: bool,
    #[ts(type = "string")]
    pub be_at_r: Decimal,
    #[ts(type = "string")]
    pub be_buffer_bps: Decimal,
    pub be_done: bool,
    pub partials: Vec<PartialExit>,
    pub trail: TrailKind,
    #[ts(type = "string")]
    pub trail_pct: Decimal,
    #[ts(type = "string")]
    pub atr_mult: Decimal,
    pub interval: String,
    pub swing_lookback: u32,
    #[ts(type = "number | null")]
    pub trail_oid: Option<u64>,
    #[ts(type = "string | null")]
    pub trail_best: Option<Decimal>,
    #[ts(type = "number | null")]
    pub time_stop_min: Option<u32>,
    #[ts(type = "string")]
    pub time_stop_r: Decimal,
    #[ts(type = "string")]
    pub best_r: Decimal,
    pub time_done: bool,
}

impl Default for Automation {
    fn default() -> Self {
        Self {
            breakeven: true,
            be_at_r: Decimal::ONE,
            be_buffer_bps: Decimal::TEN,
            be_done: false,
            partials: vec![
                PartialExit { at_r: Decimal::ONE, pct: Decimal::from(50), done: false },
                PartialExit { at_r: Decimal::TWO, pct: Decimal::from(25), done: false },
            ],
            trail: TrailKind::Off,
            trail_pct: Decimal::ONE,
            atr_mult: Decimal::TWO,
            interval: "15m".into(),
            swing_lookback: 5,
            trail_oid: None,
            trail_best: None,
            time_stop_min: None,
            time_stop_r: Decimal::new(5, 1),
            best_r: Decimal::ZERO,
            time_done: false,
        }
    }
}

impl Automation {
    pub fn fresh(&self) -> Self {
        let mut a = self.clone();
        a.be_done = false;
        a.partials.iter_mut().for_each(|p| p.done = false);
        a.trail_oid = None;
        a.trail_best = None;
        a.best_r = Decimal::ZERO;
        a.time_done = false;
        a
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AutoTemplate {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub auto: Automation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DraftTarget {
    #[ts(type = "string")]
    pub px: Decimal,
    #[ts(type = "string")]
    pub pct: Decimal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct PositionPlan {
    #[ts(type = "number")]
    pub id: i64,
    pub net: Network,
    pub account: String,
    pub market_id: String,
    pub coin: String,
    pub is_long: bool,
    pub mode: StopMode,
    pub source: TriggerSource,
    #[ts(type = "string")]
    pub slippage_pct: Decimal,
    #[ts(type = "string | null")]
    pub entry: Option<Decimal>,
    #[ts(type = "string")]
    pub size: Decimal,
    #[ts(type = "string")]
    pub initial_size: Decimal,
    #[ts(type = "string")]
    pub initial_stop: Decimal,
    #[ts(type = "string")]
    pub stop: Decimal,
    #[ts(type = "string | null")]
    pub take_profit: Option<Decimal>,
    pub targets: Vec<PlanTarget>,
    #[ts(type = "string | null")]
    pub emergency: Option<Decimal>,
    #[ts(type = "number | null")]
    pub emergency_oid: Option<u64>,
    #[ts(type = "string | null")]
    pub emergency_gap: Option<Decimal>,
    #[ts(type = "number | null")]
    pub stop_oid: Option<u64>,
    pub auto: Option<Automation>,
    pub state: PlanState,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub updated_at: i64,
    pub log: Vec<PlanEvent>,
}

impl Default for PositionPlan {
    fn default() -> Self {
        Self {
            id: 0,
            net: Network::Testnet,
            account: String::new(),
            market_id: String::new(),
            coin: String::new(),
            is_long: true,
            mode: StopMode::Exchange,
            source: TriggerSource::Mark,
            slippage_pct: Decimal::ONE,
            entry: None,
            size: Decimal::ZERO,
            initial_size: Decimal::ZERO,
            initial_stop: Decimal::ZERO,
            stop: Decimal::ZERO,
            take_profit: None,
            targets: vec![],
            emergency: None,
            emergency_oid: None,
            emergency_gap: None,
            stop_oid: None,
            auto: None,
            state: PlanState::Pending,
            created_at: 0,
            updated_at: 0,
            log: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProtectionRow {
    pub market_id: String,
    pub coin: String,
    pub protected: bool,
    pub mode: Option<StopMode>,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProState {
    pub plans: Vec<PositionPlan>,
    pub protection: Vec<ProtectionRow>,
    pub unprotected: u32,
    #[ts(type = "number | null")]
    pub ws_down_since: Option<i64>,
    pub awake: bool,
}
