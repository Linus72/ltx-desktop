use crate::tr;
use crate::account::AccountManager;
use crate::error::{AppError, Result};
use crate::hl::signing::{self, Field, Typed};
use crate::hl::wire::dec;
use crate::hl::Hyperliquid;
use crate::market::rounding::to_wire;
use crate::market::universe::now_ms;
use crate::network::Network;
use crate::types::{
    Delegation, DepositTx, SignRequest, StakingState, UserAction, ValidatorInfo, VaultInfo, WalletMode,
};
use alloy::primitives::{Address, B256};
use parking_lot::Mutex;
use rust_decimal::prelude::*;
use rust_decimal_macros::dec;
use serde_json::{json, Value};
use std::collections::HashMap;

pub struct Pending {
    digest: B256,
    main: String,
    action: Value,
    nonce: u64,
}

#[derive(Default)]
pub struct UserSigner {
    pending: Mutex<HashMap<String, Pending>>,
}

fn addr(s: &str) -> Result<Address> {
    s.trim().parse().map_err(|_| AppError::Invalid(tr!("Adresse ungültig")))
}

fn wei(amount: Decimal) -> Result<u64> {
    (amount * dec!(100000000)).trunc().to_u64().ok_or_else(|| AppError::Invalid(tr!("Betrag ungültig")))
}

fn positive(a: Decimal) -> Result<Decimal> {
    if a <= Decimal::ZERO {
        return Err(AppError::Invalid(tr!("Betrag muss größer als 0 sein")));
    }
    Ok(a.normalize())
}

impl UserSigner {
    pub fn prepare(&self, hl: &Hyperliquid, acc: &AccountManager, chain_id: u64, a: &UserAction) -> Result<SignRequest> {
        let net = hl.network();
        if net.is_mainnet() && !crate::network::mainnet_unlocked() {
            return Err(AppError::NotPermitted(tr!("Mainnet ist noch nicht freigeschaltet")));
        }
        let active = acc.active().ok_or(AppError::NoAccount)?;
        if !matches!(active.account.mode, WalletMode::WalletConnect | WalletMode::Phantom | WalletMode::Ledger) {
            return Err(AppError::NotPermitted(
                tr!("Diese Aktion muss das Hauptkonto signieren. Das geht nur mit WalletConnect, Phantom oder Ledger."),
            ));
        }
        if active.sub_account.is_some() {
            return Err(AppError::NotPermitted(tr!("Bitte zum Hauptkonto wechseln")));
        }
        let main = active.account.address.clone();
        let chain = signing::hyperliquid_chain(net);
        let sig_chain = format!("{chain_id:#x}");
        let nonce = now_ms() as u64;
        let hc = || ("hyperliquidChain", Field::Str(chain.into()));
        let (typed, action, summary, l1) = match a {
            UserAction::UsdClassTransfer { amount, to_perp } => {
                let amt = to_wire(positive(*amount)?);
                (
                    Typed {
                        primary: "HyperliquidTransaction:UsdClassTransfer".into(),
                        fields: vec![hc(), ("amount", Field::Str(amt.clone())), ("toPerp", Field::Bool(*to_perp)), ("nonce", Field::U64(nonce))],
                    },
                    json!({ "type": "usdClassTransfer", "signatureChainId": sig_chain, "hyperliquidChain": chain, "amount": amt, "toPerp": to_perp, "nonce": nonce }),
                    format!("{amt} USDC {}", if *to_perp { "Spot → Perp" } else { "Perp → Spot" }),
                    false,
                )
            }
            UserAction::SendAsset { source_dex, destination_dex, token, amount } => {
                let amt = to_wire(positive(*amount)?);
                let id = hl.token_ids.read().get(token).cloned().ok_or_else(|| AppError::Invalid(tr!("Token {} unbekannt", token)))?;
                let tok = format!("{token}:{id}");
                (
                    Typed {
                        primary: "HyperliquidTransaction:SendAsset".into(),
                        fields: vec![
                            hc(),
                            ("destination", Field::Str(main.clone())),
                            ("sourceDex", Field::Str(source_dex.clone())),
                            ("destinationDex", Field::Str(destination_dex.clone())),
                            ("token", Field::Str(tok.clone())),
                            ("amount", Field::Str(amt.clone())),
                            ("fromSubAccount", Field::Str(String::new())),
                            ("nonce", Field::U64(nonce)),
                        ],
                    },
                    json!({ "type": "sendAsset", "signatureChainId": sig_chain, "hyperliquidChain": chain, "destination": main, "sourceDex": source_dex, "destinationDex": destination_dex, "token": tok, "amount": amt, "fromSubAccount": "", "nonce": nonce }),
                    format!("{amt} {token}: {} → {}", if source_dex.is_empty() { "Perp" } else { source_dex }, if destination_dex.is_empty() { "Perp" } else { destination_dex }),
                    false,
                )
            }
            UserAction::Withdraw { destination, amount } => {
                let amt = to_wire(positive(*amount)?);
                if *amount <= Decimal::ONE {
                    return Err(AppError::Invalid(tr!("Betrag muss über der Gebühr von 1 USDC liegen")));
                }
                let dest = format!("{:#x}", addr(destination)?);
                (
                    Typed {
                        primary: "HyperliquidTransaction:Withdraw".into(),
                        fields: vec![hc(), ("destination", Field::Str(dest.clone())), ("amount", Field::Str(amt.clone())), ("time", Field::U64(nonce))],
                    },
                    json!({ "type": "withdraw3", "signatureChainId": sig_chain, "hyperliquidChain": chain, "destination": dest, "amount": amt, "time": nonce }),
                    tr!("{} USDC an {} auszahlen (Arbitrum, 1 USDC Gebühr)", amt, dest),
                    false,
                )
            }
            UserAction::TokenDelegate { validator, amount, is_undelegate } => {
                let w = wei(positive(*amount)?)?;
                (
                    Typed {
                        primary: "HyperliquidTransaction:TokenDelegate".into(),
                        fields: vec![hc(), ("validator", Field::Addr(addr(validator)?)), ("wei", Field::U64(w)), ("isUndelegate", Field::Bool(*is_undelegate)), ("nonce", Field::U64(nonce))],
                    },
                    json!({ "type": "tokenDelegate", "signatureChainId": sig_chain, "hyperliquidChain": chain, "validator": validator.to_lowercase(), "wei": w, "isUndelegate": is_undelegate, "nonce": nonce }),
                    if *is_undelegate {
                        tr!("{} HYPE abziehen von {}", amount.normalize(), validator)
                    } else {
                        tr!("{} HYPE delegieren an {}", amount.normalize(), validator)
                    },
                    false,
                )
            }
            UserAction::StakingDeposit { amount } | UserAction::StakingWithdraw { amount } => {
                let dep = matches!(a, UserAction::StakingDeposit { .. });
                let w = wei(positive(*amount)?)?;
                let (prim, ty) = if dep { ("HyperliquidTransaction:CDeposit", "cDeposit") } else { ("HyperliquidTransaction:CWithdraw", "cWithdraw") };
                (
                    Typed { primary: prim.into(), fields: vec![hc(), ("wei", Field::U64(w)), ("nonce", Field::U64(nonce))] },
                    json!({ "type": ty, "signatureChainId": sig_chain, "hyperliquidChain": chain, "wei": w, "nonce": nonce }),
                    if dep {
                        tr!("{} HYPE auf das Staking-Konto", amount.normalize())
                    } else {
                        tr!("{} HYPE vom Staking-Konto (7 Tage)", amount.normalize())
                    },
                    false,
                )
            }
            UserAction::VaultTransfer { vault, is_deposit, usd } => {
                let micro = (positive(*usd)? * dec!(1000000)).round().to_i64().ok_or_else(|| AppError::Invalid(tr!("Betrag ungültig")))?;
                let action = json!({ "type": "vaultTransfer", "vaultAddress": vault.to_lowercase(), "isDeposit": is_deposit, "usd": micro });
                let cid = signing::action_hash(&action, nonce, None, None)?;
                (
                    Typed {
                        primary: "Agent".into(),
                        fields: vec![("source", Field::Str(if net.is_mainnet() { "a" } else { "b" }.into())), ("connectionId", Field::B32(cid))],
                    },
                    action,
                    if *is_deposit {
                        tr!("{} USDC einzahlen in Vault {}", usd.normalize(), vault)
                    } else {
                        tr!("{} USDC abziehen aus Vault {}", usd.normalize(), vault)
                    },
                    true,
                )
            }
        };
        let domain = if l1 { signing::Domain { name: "Exchange", chain_id: 1337 } } else { signing::user_domain(chain_id) };
        let digest = signing::digest(&domain, &typed);
        let typed_data = signing::typed_data_json(&domain, &typed).to_string();
        let request_id = format!("ua-{nonce}");
        self.pending.lock().insert(request_id.clone(), Pending { digest, main: main.clone(), action, nonce });
        Ok(SignRequest { request_id, address: main, typed_data, summary })
    }

    pub async fn submit(&self, hl: &Hyperliquid, request_id: &str, signature: &str) -> Result<()> {
        let p = self.pending.lock().remove(request_id).ok_or_else(|| AppError::Invalid(tr!("Anfrage abgelaufen")))?;
        let sig = signing::parse_wallet_sig(signature, &p.digest, &p.main)?;
        hl.api.post(&p.action, p.nonce, &sig, None, None).await?;
        Ok(())
    }
}

pub fn deposit_tx(net: Network, amount: Decimal) -> Result<DepositTx> {
    if amount < dec!(5) {
        return Err(AppError::Invalid(tr!("Mindesteinzahlung 5 USDC. Kleinere Beträge gehen verloren.")));
    }
    let (bridge, usdc, chain_id) = match net {
        Network::Mainnet => ("0x2df1c51e09aecf9cacb7bc98cb1742757f163df7", "0xaf88d065e77c8cC2239327C5EDb3A432268e5831", 42161u64),
        Network::Testnet => ("0x08cfc1B6b2dCF36A1480b99353A354AA8AC56f89", "0x1baAbB04529D43a73232B713C0FE471f7c7334d5", 421614u64),
    };
    let units = (amount * dec!(1000000)).trunc().to_u128().ok_or_else(|| AppError::Invalid(tr!("Betrag ungültig")))?;
    let to: Address = bridge.parse().map_err(|_| AppError::Other(tr!("Bridge-Adresse")))?;
    let data = format!("0xa9059cbb{}{:064x}", hex::encode(B256::left_padding_from(to.as_slice())), units);
    Ok(DepositTx {
        to: usdc.to_string(),
        data,
        value: "0x0".into(),
        chain_id,
        summary: tr!("{} USDC über die Arbitrum-Bridge einzahlen", amount.normalize()),
    })
}

fn vault_from(v: &Value, equity: Option<Decimal>) -> Option<VaultInfo> {
    let num = |k: &str| v.get(k).and_then(dec);
    let pnl = v
        .get("portfolio")
        .and_then(|p| p.as_array())
        .and_then(|a| a.iter().find(|x| x.get(0).and_then(|n| n.as_str()) == Some("month")))
        .and_then(|x| x.get(1)?.get("pnlHistory")?.as_array().cloned())
        .map(|a| a.iter().filter_map(|p| Some((p.get(0)?.as_i64()?, dec(p.get(1)?)?))).collect())
        .unwrap_or_default();
    Some(VaultInfo {
        address: v.get("vaultAddress")?.as_str()?.to_lowercase(),
        name: v.get("name").and_then(|x| x.as_str()).unwrap_or("Vault").to_string(),
        leader: v.get("leader").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        description: v.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        apr_pct: num("apr").map(|a| (a * Decimal::ONE_HUNDRED).round_dp(2)),
        tvl: num("tvl").or_else(|| num("maxDistributable")),
        user_equity: equity,
        max_withdrawable: num("maxWithdrawable"),
        allow_deposits: v.get("allowDeposits").and_then(|b| b.as_bool()).unwrap_or(true),
        is_closed: v.get("isClosed").and_then(|b| b.as_bool()).unwrap_or(false),
        followers: v.get("followers").and_then(|f| f.as_array()).map(|a| a.len() as u32).unwrap_or(0),
        pnl_history: pnl,
    })
}

pub async fn vaults(hl: &Hyperliquid, user: Option<&str>, extra: &[String]) -> Result<Vec<VaultInfo>> {
    let mut equities: HashMap<String, Decimal> = HashMap::new();
    if let Some(u) = user {
        if let Ok(v) = hl.info.post(json!({ "type": "userVaultEquities", "user": u }), 0).await {
            for e in v.as_array().into_iter().flatten() {
                if let (Some(a), Some(eq)) = (e.get("vaultAddress").and_then(|x| x.as_str()), e.get("equity").and_then(dec)) {
                    equities.insert(a.to_lowercase(), eq);
                }
            }
        }
    }
    let mut out: HashMap<String, VaultInfo> = HashMap::new();
    if let Ok(v) = hl.info.info("vaultSummaries").await {
        for s in v.as_array().into_iter().flatten() {
            if let Some(info) = vault_from(s, None) {
                out.insert(info.address.clone(), info);
            }
        }
    }
    let mut detail: Vec<String> = equities.keys().cloned().collect();
    detail.extend(extra.iter().map(|s| s.to_lowercase()));
    for a in detail {
        if let Ok(v) = vault_details_raw(hl, &a, user).await {
            if let Some(info) = vault_from(&v, equities.get(&a).copied()) {
                out.insert(a, info);
            }
        }
    }
    for (a, eq) in equities {
        if let Some(v) = out.get_mut(&a) {
            v.user_equity = Some(eq);
        }
    }
    let mut list: Vec<VaultInfo> = out.into_values().collect();
    list.sort_by_key(|x| std::cmp::Reverse(x.tvl.unwrap_or_default()));
    Ok(list)
}

async fn vault_details_raw(hl: &Hyperliquid, address: &str, user: Option<&str>) -> Result<Value> {
    let mut body = json!({ "type": "vaultDetails", "vaultAddress": address });
    if let Some(u) = user {
        body["user"] = json!(u);
    }
    hl.info.post(body, 0).await
}

pub async fn vault_details(hl: &Hyperliquid, address: &str, user: Option<&str>) -> Result<VaultInfo> {
    let v = vault_details_raw(hl, address, user).await?;
    let eq = v.get("followerState").and_then(|f| f.get("vaultEquity")).and_then(dec);
    vault_from(&v, eq).ok_or_else(|| AppError::Invalid(tr!("Vault nicht gefunden")))
}

pub async fn staking(hl: &Hyperliquid, user: Option<&str>) -> Result<StakingState> {
    let mut st = StakingState::default();
    if let Ok(v) = hl.info.info("validatorSummaries").await {
        st.validators = v
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| {
                let stats = x.get("stats").and_then(|s| s.as_array());
                let week = stats.and_then(|a| a.iter().find(|p| p.get(0).and_then(|n| n.as_str()) == Some("week"))).and_then(|p| p.get(1));
                Some(ValidatorInfo {
                    address: x.get("validator")?.as_str()?.to_lowercase(),
                    name: x.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string(),
                    description: x.get("description").and_then(|n| n.as_str()).unwrap_or("").to_string(),
                    stake: x.get("stake").and_then(dec).map(|s| (s / dec!(100000000)).round_dp(2)).unwrap_or_default(),
                    commission_pct: x.get("commission").and_then(dec).map(|c| (c * Decimal::ONE_HUNDRED).round_dp(2)).unwrap_or_default(),
                    is_active: x.get("isActive").and_then(|b| b.as_bool()).unwrap_or(false),
                    is_jailed: x.get("isJailed").and_then(|b| b.as_bool()).unwrap_or(false),
                    apr_pct: week.and_then(|w| w.get("predictedApr")).and_then(dec).map(|a| (a * Decimal::ONE_HUNDRED).round_dp(2)),
                    uptime_pct: week.and_then(|w| w.get("uptimeFraction")).and_then(dec).map(|a| (a * Decimal::ONE_HUNDRED).round_dp(2)),
                })
            })
            .collect();
        st.validators.sort_by_key(|x| std::cmp::Reverse(x.stake));
    }
    let Some(u) = user else { return Ok(st) };
    if let Ok(s) = hl.info.post(json!({ "type": "delegatorSummary", "user": u }), 0).await {
        st.delegated = s.get("delegated").and_then(dec).unwrap_or_default();
        st.undelegated = s.get("undelegated").and_then(dec).unwrap_or_default();
        st.pending_withdrawal = s.get("totalPendingWithdrawal").and_then(dec).unwrap_or_default();
        st.n_pending = s.get("nPendingWithdrawals").and_then(|n| n.as_u64()).unwrap_or(0) as u32;
    }
    if let Ok(d) = hl.info.post(json!({ "type": "delegations", "user": u }), 0).await {
        st.delegations = d
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| {
                Some(Delegation {
                    validator: x.get("validator")?.as_str()?.to_lowercase(),
                    amount: x.get("amount").and_then(dec)?,
                    locked_until: x.get("lockedUntilTimestamp").and_then(|t| t.as_i64()).unwrap_or(0),
                })
            })
            .collect();
    }
    if let Ok(r) = hl.info.post(json!({ "type": "delegatorRewards", "user": u }), 20).await {
        st.rewards_total = r.as_array().into_iter().flatten().filter_map(|x| x.get("totalAmount").and_then(dec)).sum();
    }
    Ok(st)
}
