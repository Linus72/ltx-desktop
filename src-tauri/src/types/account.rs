use crate::network::Network;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum WalletMode {
    WalletConnect,
    ApiWallet,
    ReadOnly,
    Phantom,
    Ledger,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SubAccountInfo {
    pub name: String,
    pub address: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AccountInfo {
    pub id: String,
    pub label: String,
    pub address: String,
    pub mode: WalletMode,
    pub agent_address: Option<String>,
    pub network: Network,
    #[serde(default)]
    pub sub_accounts: Vec<SubAccountInfo>,
    #[ts(type = "number")]
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ActiveAccount {
    pub account: AccountInfo,
    pub user: String,
    pub sub_account: Option<String>,
    pub can_trade: bool,
    pub can_sign_user: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Position {
    pub market_id: String,
    pub coin: String,
    pub dex: String,
    #[ts(type = "string")]
    pub szi: Decimal,
    #[ts(type = "string")]
    pub size: Decimal,
    pub is_long: bool,
    #[ts(type = "string | null")]
    pub entry_px: Option<Decimal>,
    #[ts(type = "string | null")]
    pub mark_px: Option<Decimal>,
    #[ts(type = "string")]
    pub position_value: Decimal,
    #[ts(type = "string")]
    pub unrealized_pnl: Decimal,
    #[ts(type = "string")]
    pub roe_pct: Decimal,
    #[ts(type = "string | null")]
    pub liq_px: Option<Decimal>,
    #[ts(type = "string")]
    pub margin_used: Decimal,
    pub leverage: u32,
    pub is_cross: bool,
    pub max_leverage: Option<u32>,
    #[ts(type = "string | null")]
    pub funding_since_open: Option<Decimal>,
    #[ts(type = "string | null")]
    pub tp: Option<Decimal>,
    #[ts(type = "string | null")]
    pub sl: Option<Decimal>,
    #[ts(type = "string | null")]
    pub tp_pnl: Option<Decimal>,
    #[ts(type = "string | null")]
    pub sl_pnl: Option<Decimal>,
    pub tps: Vec<PositionTp>,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PositionTp {
    #[ts(type = "number")]
    pub oid: u64,
    #[ts(type = "string")]
    pub px: Decimal,
    #[ts(type = "string")]
    pub sz: Decimal,
    #[ts(type = "string")]
    pub pct: Decimal,
    #[ts(type = "string | null")]
    pub pnl: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OpenOrder {
    pub market_id: String,
    pub coin: String,
    #[ts(type = "number")]
    pub oid: u64,
    pub cloid: Option<String>,
    pub is_buy: bool,
    #[ts(type = "string")]
    pub limit_px: Decimal,
    #[ts(type = "string")]
    pub sz: Decimal,
    #[ts(type = "string")]
    pub orig_sz: Decimal,
    #[ts(type = "string")]
    pub filled_sz: Decimal,
    #[ts(type = "number")]
    pub timestamp: i64,
    pub order_type: String,
    pub tif: Option<String>,
    pub reduce_only: bool,
    pub is_trigger: bool,
    #[ts(type = "string | null")]
    pub trigger_px: Option<Decimal>,
    pub trigger_condition: String,
    pub is_position_tpsl: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Fill {
    pub market_id: Option<String>,
    pub coin: String,
    #[ts(type = "string")]
    pub px: Decimal,
    #[ts(type = "string")]
    pub sz: Decimal,
    pub is_buy: bool,
    #[ts(type = "number")]
    pub time: i64,
    pub dir: String,
    #[ts(type = "string")]
    pub closed_pnl: Decimal,
    #[ts(type = "string")]
    pub fee: Decimal,
    pub fee_token: String,
    #[ts(type = "number")]
    pub oid: u64,
    #[ts(type = "number")]
    pub tid: u64,
    pub crossed: bool,
    #[ts(type = "string")]
    pub notional: Decimal,
    pub hash: String,
    #[ts(type = "string")]
    pub start_position: Decimal,
    pub liquidation: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FundingPayment {
    pub coin: String,
    #[ts(type = "number")]
    pub time: i64,
    #[ts(type = "string")]
    pub usdc: Decimal,
    #[ts(type = "string")]
    pub szi: Decimal,
    #[ts(type = "string")]
    pub rate: Decimal,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SpotBalance {
    pub coin: String,
    pub token: Option<u32>,
    #[ts(type = "string")]
    pub total: Decimal,
    #[ts(type = "string")]
    pub hold: Decimal,
    #[ts(type = "string")]
    pub available: Decimal,
    #[ts(type = "string")]
    pub entry_ntl: Decimal,
    #[ts(type = "string | null")]
    pub usd_value: Option<Decimal>,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DexMargin {
    pub dex: String,
    #[ts(type = "string")]
    pub account_value: Decimal,
    #[ts(type = "string")]
    pub margin_used: Decimal,
    #[ts(type = "string")]
    pub total_ntl: Decimal,
    #[ts(type = "string")]
    pub withdrawable: Decimal,
    #[ts(type = "string")]
    pub maintenance: Decimal,
    #[ts(type = "string")]
    pub cross_account_value: Decimal,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    #[ts(type = "string")]
    pub perp_value: Decimal,
    #[ts(type = "string")]
    pub spot_value: Decimal,
    #[ts(type = "string")]
    pub total_value: Decimal,
    #[ts(type = "string")]
    pub margin_used: Decimal,
    #[ts(type = "string")]
    pub withdrawable: Decimal,
    #[ts(type = "string")]
    pub unrealized_pnl: Decimal,
    #[ts(type = "string | null")]
    pub margin_ratio_pct: Option<Decimal>,
    #[ts(type = "string | null")]
    pub margin_usage_pct: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ActiveAssetView {
    pub coin: String,
    pub leverage: u32,
    pub is_cross: bool,
    #[ts(type = "[string, string]")]
    pub max_trade_szs: [Decimal; 2],
    #[ts(type = "[string, string]")]
    pub available: [Decimal; 2],
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AccountSnapshot {
    pub active: Option<ActiveAccount>,
    pub summary: AccountSummary,
    pub margins: Vec<DexMargin>,
    pub positions: Vec<Position>,
    pub open_orders: Vec<OpenOrder>,
    pub fills: Vec<Fill>,
    pub fundings: Vec<FundingPayment>,
    pub balances: Vec<SpotBalance>,
    pub asset: Option<ActiveAssetView>,
    pub fees: Option<FeeRates>,
    pub twaps: Vec<super::TwapView>,
    pub loading: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SignRequest {
    pub request_id: String,
    pub address: String,
    pub typed_data: String,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoricOrder {
    pub order: OpenOrder,
    pub status: String,
    #[ts(type = "number")]
    pub status_time: i64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FeeRates {
    #[ts(type = "string")]
    pub taker: Decimal,
    #[ts(type = "string")]
    pub maker: Decimal,
    #[ts(type = "string")]
    pub spot_taker: Decimal,
    #[ts(type = "string")]
    pub spot_maker: Decimal,
    #[ts(type = "string")]
    pub volume_14d: Decimal,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum OrderStatusView {
    Resting {
        #[ts(type = "number")]
        oid: u64,
    },
    Filled {
        #[ts(type = "number")]
        oid: u64,
        #[ts(type = "string")]
        total_sz: Decimal,
        #[ts(type = "string")]
        avg_px: Decimal,
    },
    Waiting {
        what: String,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OrderResult {
    pub statuses: Vec<OrderStatusView>,
    pub ok: bool,
    pub message: String,
    #[ts(type = "number")]
    pub core_us: u64,
    #[ts(type = "number")]
    pub exchange_ms: u64,
    pub via_ws: bool,
}
