pub mod history;
pub mod parse;
pub mod stream;

use crate::db::Db;
use crate::error::{AppError, Result};
use crate::hl::signing::{self, Field, NonceGen, Typed};
use crate::hl::Hyperliquid;
use crate::hub::Hub;
use crate::market::universe::{now_ms, UniverseService};
use crate::network::Network;
use crate::types::{AccountInfo, AccountSnapshot, ActiveAccount, SignRequest, SubAccountInfo, WalletMode};
use alloy::signers::local::PrivateKeySigner;
use parking_lot::{Mutex, RwLock};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::watch;

const ACCOUNTS_KEY: &str = "accounts";
const ACTIVE_KEY: &str = "active_account";
pub const AGENT_NAME: &str = "LTX";

pub type TradingCtx = (Arc<PrivateKeySigner>, Option<String>, Arc<NonceGen>, ActiveAccount);

pub struct Active {
    pub info: ActiveAccount,
    pub signer: Option<Arc<PrivateKeySigner>>,
    pub vault: Option<String>,
}

struct PendingAgent {
    mode: WalletMode,
    signer: PrivateKeySigner,
    main: String,
    action: Value,
    nonce: u64,
    digest: alloy::primitives::B256,
    label: String,
}

pub struct AccountManager {
    db: Arc<Db>,
    hub: Arc<Hub>,
    app: Option<tauri::AppHandle>,
    accounts: RwLock<Vec<AccountInfo>>,
    active: RwLock<Option<Active>>,
    pub snapshot: Arc<RwLock<AccountSnapshot>>,
    task: Mutex<Option<tokio::task::JoinHandle<()>>>,
    coin: watch::Sender<Option<String>>,
    pending: Mutex<HashMap<String, PendingAgent>>,
    nonces: Mutex<HashMap<String, Arc<NonceGen>>>,
}

fn norm(addr: &str) -> Result<String> {
    let a = addr.trim().to_lowercase();
    if a.len() != 42 || !a.starts_with("0x") || !a[2..].chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::Invalid("Adresse ungültig (0x + 40 Hex-Zeichen)".into()));
    }
    Ok(a)
}

impl AccountManager {
    pub fn new(db: Arc<Db>, hub: Arc<Hub>, app: Option<tauri::AppHandle>) -> Self {
        let accounts: Vec<AccountInfo> = db.get(ACCOUNTS_KEY).ok().flatten().unwrap_or_default();
        let (coin, _) = watch::channel(None);
        Self {
            db,
            hub,
            app,
            accounts: RwLock::new(accounts),
            active: RwLock::new(None),
            snapshot: Arc::new(RwLock::new(AccountSnapshot::default())),
            task: Mutex::new(None),
            coin,
            pending: Mutex::new(HashMap::new()),
            nonces: Mutex::new(HashMap::new()),
        }
    }

    fn save(&self) -> Result<()> {
        self.db.set(ACCOUNTS_KEY, &*self.accounts.read())
    }

    pub fn list(&self, net: Network) -> Vec<AccountInfo> {
        self.accounts.read().iter().filter(|a| a.network == net).cloned().collect()
    }

    fn add(&self, info: AccountInfo) -> Result<AccountInfo> {
        {
            let mut list = self.accounts.write();
            if let Some(pos) = list.iter().position(|a| a.id == info.id) {
                if let Some(old) = list[pos].agent_address.clone() {
                    if Some(&old) != info.agent_address.as_ref() {
                        let _ = crate::keys::delete(&old);
                    }
                }
                list.remove(pos);
            }
            list.push(info.clone());
        }
        self.save()?;
        Ok(info)
    }

    pub fn add_watch(&self, net: Network, address: &str, label: &str) -> Result<AccountInfo> {
        let address = norm(address)?;
        self.add(AccountInfo {
            id: format!("{}:{address}:c", net.as_str()),
            label: if label.is_empty() { "Beobachten".into() } else { label.to_string() },
            address,
            mode: WalletMode::ReadOnly,
            agent_address: None,
            network: net,
            sub_accounts: vec![],
            created_at: now_ms(),
        })
    }

    pub async fn import_api_wallet(&self, hl: &Hyperliquid, main: &str, label: &str) -> Result<AccountInfo> {
        let main = norm(main)?;
        let signer = crate::keys::read_clipboard_key()?;
        let agent = format!("{:#x}", signer.address());
        if agent == main {
            return Err(AppError::Invalid(
                "Das ist der Key des Hauptkontos. Bitte eine API-Wallet von app.hyperliquid.xyz verwenden.".into(),
            ));
        }
        let role = hl.info.post(json!({ "type": "userRole", "user": agent }), 0).await?;
        let r = role.get("role").and_then(|r| r.as_str()).unwrap_or("missing");
        let owner = role.get("data").and_then(|d| d.get("user")).and_then(|u| u.as_str()).map(|s| s.to_lowercase());
        if r != "agent" {
            return Err(AppError::Invalid(format!("Diese API-Wallet ist im {} nicht freigegeben (Rolle: {r})", if hl.network().is_mainnet() { "Mainnet" } else { "Testnet" })));
        }
        if owner.as_deref() != Some(main.as_str()) {
            return Err(AppError::Invalid("Die API-Wallet gehört zu einem anderen Hauptkonto".into()));
        }
        crate::keys::store(&signer)?;
        let net = hl.network();
        self.add(AccountInfo {
            id: format!("{}:{main}:b", net.as_str()),
            label: if label.is_empty() { "API-Wallet".into() } else { label.to_string() },
            address: main,
            mode: WalletMode::ApiWallet,
            agent_address: Some(agent),
            network: net,
            sub_accounts: vec![],
            created_at: now_ms(),
        })
    }

    pub fn prepare_agent(&self, net: Network, main: &str, chain_id: u64, label: &str, mode: WalletMode) -> Result<SignRequest> {
        let main = norm(main)?;
        let signer = PrivateKeySigner::random();
        let agent = format!("{:#x}", signer.address());
        let nonce = now_ms() as u64;
        let chain = signing::hyperliquid_chain(net);
        let typed = Typed {
            primary: "HyperliquidTransaction:ApproveAgent".into(),
            fields: vec![
                ("hyperliquidChain", Field::Str(chain.into())),
                ("agentAddress", Field::Addr(signer.address())),
                ("agentName", Field::Str(AGENT_NAME.into())),
                ("nonce", Field::U64(nonce)),
            ],
        };
        let domain = signing::user_domain(chain_id);
        let digest = signing::digest(&domain, &typed);
        let typed_data = signing::typed_data_json(&domain, &typed).to_string();
        let action = json!({
            "type": "approveAgent",
            "signatureChainId": format!("{chain_id:#x}"),
            "hyperliquidChain": chain,
            "agentAddress": agent,
            "agentName": AGENT_NAME,
            "nonce": nonce,
        });
        let request_id = format!("agent-{nonce}");
        self.pending.lock().insert(
            request_id.clone(),
            PendingAgent { mode, signer, main: main.clone(), action, nonce, digest, label: label.to_string() },
        );
        Ok(SignRequest {
            request_id,
            address: main,
            typed_data,
            summary: format!("LTX als API-Wallet „{AGENT_NAME}“ freigeben ({chain})"),
        })
    }

    pub async fn finish_agent(&self, hl: &Hyperliquid, request_id: &str, signature: &str) -> Result<AccountInfo> {
        let p = self
            .pending
            .lock()
            .remove(request_id)
            .ok_or_else(|| AppError::Invalid("Anfrage abgelaufen, bitte neu verbinden".into()))?;
        let sig = signing::parse_wallet_sig(signature, &p.digest, &p.main)?;
        hl.api.post(&p.action, p.nonce, &sig, None, None).await?;
        crate::keys::store(&p.signer)?;
        let net = hl.network();
        let (suffix, default_label) = match p.mode {
            WalletMode::Phantom => ("p", "Phantom"),
            WalletMode::Ledger => ("l", "Ledger"),
            _ => ("a", "WalletConnect"),
        };
        self.add(AccountInfo {
            id: format!("{}:{}:{suffix}", net.as_str(), p.main),
            label: if p.label.is_empty() { default_label.into() } else { p.label },
            address: p.main,
            mode: p.mode,
            agent_address: Some(format!("{:#x}", p.signer.address())),
            network: net,
            sub_accounts: vec![],
            created_at: now_ms(),
        })
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        let removed = {
            let mut list = self.accounts.write();
            let pos = list.iter().position(|a| a.id == id);
            pos.map(|p| list.remove(p))
        };
        if let Some(a) = removed {
            if let Some(agent) = a.agent_address {
                crate::keys::delete(&agent)?;
            }
            if self.active.read().as_ref().map(|x| x.info.account.id.as_str()) == Some(id) {
                self.deactivate();
            }
        }
        self.save()
    }

    pub async fn refresh_sub_accounts(&self, hl: &Hyperliquid, id: &str) -> Result<Vec<SubAccountInfo>> {
        let addr = self
            .accounts
            .read()
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.address.clone())
            .ok_or(AppError::NoAccount)?;
        let v = hl.info.post(json!({ "type": "subAccounts", "user": addr }), 0).await?;
        let subs: Vec<SubAccountInfo> = v
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| {
                Some(SubAccountInfo {
                    name: s.get("name")?.as_str()?.to_string(),
                    address: s.get("subAccountUser")?.as_str()?.to_lowercase(),
                })
            })
            .collect();
        if let Some(a) = self.accounts.write().iter_mut().find(|a| a.id == id) {
            a.sub_accounts = subs.clone();
        }
        self.save()?;
        Ok(subs)
    }

    pub fn deactivate(&self) {
        if let Some(t) = self.task.lock().take() {
            t.abort();
        }
        *self.active.write() = None;
        *self.snapshot.write() = AccountSnapshot::default();
        let _ = self.db.delete(ACTIVE_KEY);
        self.hub.emit(crate::types::AppEvent::Account(Box::default()));
    }

    pub fn activate(&self, hl: Arc<Hyperliquid>, uni: Arc<UniverseService>, id: &str, sub: Option<String>) -> Result<ActiveAccount> {
        let info = self.accounts.read().iter().find(|a| a.id == id).cloned().ok_or(AppError::NoAccount)?;
        if info.network != hl.network() {
            return Err(AppError::Invalid("Konto gehört zu einem anderen Netz".into()));
        }
        let sub = match sub {
            Some(s) => Some(norm(&s)?),
            None => None,
        };
        let signer = match &info.agent_address {
            Some(a) => match crate::keys::load(a) {
                Ok(s) => Some(Arc::new(s)),
                Err(e) => {
                    tracing::warn!(error = %e, "Agent-Key nicht in der Keychain");
                    None
                }
            },
            None => None,
        };
        let user = sub.clone().unwrap_or_else(|| info.address.clone());
        let active = ActiveAccount {
            can_trade: signer.is_some() && info.mode != WalletMode::ReadOnly,
            can_sign_user: matches!(info.mode, WalletMode::WalletConnect | WalletMode::Phantom),
            account: info,
            user: user.clone(),
            sub_account: sub.clone(),
        };
        if let Some(t) = self.task.lock().take() {
            t.abort();
        }
        *self.active.write() = Some(Active { info: active.clone(), signer, vault: sub.clone() });
        *self.snapshot.write() = AccountSnapshot { active: Some(active.clone()), loading: true, ..Default::default() };
        let _ = self.db.set(ACTIVE_KEY, &json!({ "id": id, "sub": sub }));
        let task = stream::spawn(
            hl,
            uni,
            user,
            self.snapshot.clone(),
            self.hub.clone(),
            self.coin.subscribe(),
            self.app.clone(),
            self.db.clone(),
        );
        *self.task.lock() = Some(task);
        Ok(active)
    }

    pub fn restore(&self, hl: Arc<Hyperliquid>, uni: Arc<UniverseService>) {
        let saved: Option<Value> = self.db.get(ACTIVE_KEY).ok().flatten();
        if let Some(v) = saved {
            if let Some(id) = v.get("id").and_then(|i| i.as_str()) {
                let sub = v.get("sub").and_then(|s| s.as_str()).map(|s| s.to_string());
                if let Err(e) = self.activate(hl, uni, id, sub) {
                    tracing::info!(error = %e, "Gespeichertes Konto nicht aktivierbar");
                }
            }
        }
    }

    pub fn set_coin(&self, coin: Option<String>) {
        self.coin.send_if_modified(|c| {
            if *c != coin {
                *c = coin;
                true
            } else {
                false
            }
        });
    }

    pub fn active(&self) -> Option<ActiveAccount> {
        self.active.read().as_ref().map(|a| a.info.clone())
    }

    pub fn trading_ctx(&self) -> Result<TradingCtx> {
        let g = self.active.read();
        let a = g.as_ref().ok_or(AppError::NoAccount)?;
        if a.info.account.mode == WalletMode::ReadOnly {
            return Err(AppError::NotPermitted("Nur-Lesen-Konto kann nicht handeln".into()));
        }
        let signer = a.signer.clone().ok_or_else(|| AppError::Keychain("Agent-Key fehlt in der Keychain".into()))?;
        let key = format!("{:#x}", signer.address());
        let nonces = self.nonces.lock().entry(key).or_default().clone();
        Ok((signer, a.vault.clone(), nonces, a.info.clone()))
    }
}
