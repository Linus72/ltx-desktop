use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum UserAction {
    #[serde(rename_all = "camelCase")]
    UsdClassTransfer {
        #[ts(type = "string")]
        amount: Decimal,
        to_perp: bool,
    },
    #[serde(rename_all = "camelCase")]
    SendAsset {
        source_dex: String,
        destination_dex: String,
        token: String,
        #[ts(type = "string")]
        amount: Decimal,
    },
    #[serde(rename_all = "camelCase")]
    Withdraw {
        destination: String,
        #[ts(type = "string")]
        amount: Decimal,
    },
    #[serde(rename_all = "camelCase")]
    TokenDelegate {
        validator: String,
        #[ts(type = "string")]
        amount: Decimal,
        is_undelegate: bool,
    },
    #[serde(rename_all = "camelCase")]
    StakingDeposit {
        #[ts(type = "string")]
        amount: Decimal,
    },
    #[serde(rename_all = "camelCase")]
    StakingWithdraw {
        #[ts(type = "string")]
        amount: Decimal,
    },
    #[serde(rename_all = "camelCase")]
    VaultTransfer {
        vault: String,
        is_deposit: bool,
        #[ts(type = "string")]
        usd: Decimal,
    },
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DepositTx {
    pub to: String,
    pub data: String,
    pub value: String,
    #[ts(type = "number")]
    pub chain_id: u64,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VaultInfo {
    pub address: String,
    pub name: String,
    pub leader: String,
    pub description: String,
    #[ts(type = "string | null")]
    pub apr_pct: Option<Decimal>,
    #[ts(type = "string | null")]
    pub tvl: Option<Decimal>,
    #[ts(type = "string | null")]
    pub user_equity: Option<Decimal>,
    #[ts(type = "string | null")]
    pub max_withdrawable: Option<Decimal>,
    pub allow_deposits: bool,
    pub is_closed: bool,
    pub followers: u32,
    #[ts(type = "Array<[number, string]>")]
    pub pnl_history: Vec<(i64, Decimal)>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ValidatorInfo {
    pub address: String,
    pub name: String,
    pub description: String,
    #[ts(type = "string")]
    pub stake: Decimal,
    #[ts(type = "string")]
    pub commission_pct: Decimal,
    pub is_active: bool,
    pub is_jailed: bool,
    #[ts(type = "string | null")]
    pub apr_pct: Option<Decimal>,
    #[ts(type = "string | null")]
    pub uptime_pct: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Delegation {
    pub validator: String,
    #[ts(type = "string")]
    pub amount: Decimal,
    #[ts(type = "number")]
    pub locked_until: i64,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StakingState {
    #[ts(type = "string")]
    pub delegated: Decimal,
    #[ts(type = "string")]
    pub undelegated: Decimal,
    #[ts(type = "string")]
    pub pending_withdrawal: Decimal,
    pub n_pending: u32,
    pub delegations: Vec<Delegation>,
    #[ts(type = "string")]
    pub rewards_total: Decimal,
    pub validators: Vec<ValidatorInfo>,
}
