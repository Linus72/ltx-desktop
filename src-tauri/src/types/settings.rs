use crate::network::Network;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RiskLimits {
    #[ts(type = "string")]
    pub max_order_usd: Decimal,
    pub max_leverage: u32,
    #[ts(type = "string")]
    pub max_price_deviation_pct: Decimal,
}

impl Default for RiskLimits {
    fn default() -> Self {
        Self { max_order_usd: dec!(1000), max_leverage: 10, max_price_deviation_pct: dec!(5) }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Hotkey {
    pub action: String,
    pub combo: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub network: Network,
    pub mainnet_unlocked: bool,
    pub risk: RiskLimits,
    pub one_click: bool,
    #[ts(type = "string")]
    pub slippage_pct: Decimal,
    pub hotkeys: Vec<Hotkey>,
    pub fill_sound: bool,
    pub fill_notify: bool,
    pub listing_notify: bool,
    pub alert_notify: bool,
    pub dead_man_secs: Option<u32>,
    pub reown_project_id: Option<String>,
    pub book_depth: u32,
    #[ts(type = "string")]
    pub tape_min_usd: Decimal,
    pub feed_fps: u32,
    pub language: String,
    pub theme: String,
    pub density: String,
    pub up_red: bool,
    pub show_ticker: bool,
    pub onboarded: bool,
    pub accent: Option<String>,
    pub auto_update: bool,
    pub dns_over_https: bool,
    pub risk_notice_accepted: bool,
    pub pro: ProSettings,
    pub remote: RemoteSettings,
    pub security: SecuritySettings,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct SecuritySettings {
    #[ts(type = "string")]
    pub touch_id_above_usd: Decimal,
    pub lock_minutes: u32,
}

impl Default for SecuritySettings {
    fn default() -> Self {
        Self { touch_id_above_usd: dec!(1000), lock_minutes: 15 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RemoteSettings {
    pub telegram: bool,
    #[ts(type = "number | null")]
    pub chat_id: Option<i64>,
    pub alarm_stop: bool,
    pub alarm_emergency: bool,
    pub alarm_disconnect: bool,
    pub alarm_screener: bool,
    pub alarm_daily_limit: bool,
}

impl Default for RemoteSettings {
    fn default() -> Self {
        Self {
            telegram: false,
            chat_id: None,
            alarm_stop: true,
            alarm_emergency: true,
            alarm_disconnect: true,
            alarm_screener: true,
            alarm_daily_limit: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ProSettings {
    pub stop_mode: super::StopMode,
    pub trigger_source: super::TriggerSource,
    #[ts(type = "string")]
    pub stealth_slippage_pct: Decimal,
    #[ts(type = "string")]
    pub emergency_factor: Decimal,
    #[ts(type = "string")]
    pub emergency_liq_gap_pct: Decimal,
    #[ts(type = "string")]
    pub emergency_max_r: Decimal,
    pub materialize_after_secs: u32,
    pub keep_awake: bool,
    pub disconnect_alarm: bool,
}

impl Default for ProSettings {
    fn default() -> Self {
        Self {
            stop_mode: super::StopMode::Exchange,
            trigger_source: super::TriggerSource::Mark,
            stealth_slippage_pct: dec!(1),
            emergency_factor: dec!(2),
            emergency_liq_gap_pct: dec!(1),
            emergency_max_r: dec!(2.5),
            materialize_after_secs: 30,
            keep_awake: true,
            disconnect_alarm: true,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            network: Network::Testnet,
            mainnet_unlocked: false,
            risk: RiskLimits::default(),
            one_click: false,
            slippage_pct: dec!(1),
            hotkeys: default_hotkeys(),
            fill_sound: false,
            fill_notify: false,
            listing_notify: true,
            alert_notify: true,
            dead_man_secs: None,
            reown_project_id: None,
            book_depth: 20,
            tape_min_usd: Decimal::ZERO,
            feed_fps: 60,
            language: "auto".into(),
            theme: "glas".into(),
            density: "kompakt".into(),
            up_red: false,
            show_ticker: true,
            onboarded: false,
            accent: None,
            auto_update: true,
            dns_over_https: false,
            risk_notice_accepted: false,
            pro: ProSettings::default(),
            remote: RemoteSettings::default(),
            security: SecuritySettings::default(),
        }
    }
}

pub fn default_hotkeys() -> Vec<Hotkey> {
    let h = |a: &str, c: &str, e: bool| Hotkey { action: a.into(), combo: c.into(), enabled: e };
    vec![
        h("palette", "Mod+K", true),
        h("page.perps", "Mod+1", true),
        h("page.spot", "Mod+2", true),
        h("page.markets", "Mod+3", true),
        h("page.portfolio", "Mod+4", true),
        h("page.orders", "Mod+5", true),
        h("focus.size", "Mod+Shift+S", true),
        h("focus.price", "Mod+Shift+P", true),
        h("order.buy", "Mod+Shift+B", false),
        h("order.sell", "Mod+Shift+X", false),
        h("order.cancelAll", "Mod+Shift+C", false),
        h("order.closePosition", "Mod+Shift+Q", false),
    ]
}
