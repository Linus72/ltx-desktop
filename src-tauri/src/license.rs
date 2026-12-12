use crate::error::{AppError, Result};
use crate::market::universe::now_ms;
use crate::state::AppState;
use crate::types::{AppEvent, LicenseState, LicenseStatus, Notice, NoticeLevel, OrderDraft, StopMode};
use alloy::primitives::{Address, Signature};
use alloy::signers::local::PrivateKeySigner;
use alloy::signers::SignerSync;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use tauri::{AppHandle, Manager};

pub const ISSUER: &str = "0xd124010f215ead2195232653429cbb521e884e17";
pub const PRO_MSG: &str = "Diese Funktion braucht eine LTX-Pro-Lizenz (Einstellungen → Lizenz).";
pub const PRODUCT: &str = "LTX Pro";
const PREFIX: &str = "LTXPRO1.";
const SERVICE: &str = "com.ltx.terminal.license";
const CHECK_SECS: u64 = 30;

const GATED: &[&str] = &[
    "pro_templates",
    "pro_template_save",
    "pro_template_delete",
    "pro_set_auto",
    "screener_filters",
    "screener_save_filter",
    "screener_delete_filter",
    "screener_set_alarm",
    "screener_open",
    "algo_submit",
    "algo_resume",
    "pair_quote",
    "pair_ratio",
    "pair_open",
    "carry_markets",
    "carry_quote",
    "sessions_get",
    "sessions_save",
    "market_hours",
    "calendar_list",
    "calendar_add",
    "calendar_delete",
    "calendar_import",
    "outcomes",
    "exec_report",
    "portfolio_risk",
    "tax_export",
    "telegram_set_token",
    "telegram_test",
    "plugin_inspect",
    "plugin_install",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct License {
    pub product: String,
    pub v: u32,
    pub id: String,
    pub name: String,
    pub issued: i64,
    pub expires: Option<i64>,
}

struct Current {
    license: Option<License>,
    error: Option<String>,
}

static CURRENT: LazyLock<RwLock<Current>> = LazyLock::new(|| RwLock::new(Current { license: None, error: None }));

pub fn issuer() -> Address {
    ISSUER.parse().unwrap_or(Address::ZERO)
}

pub fn sign(l: &License, signer: &PrivateKeySigner) -> Result<String> {
    let payload = serde_json::to_vec(l).map_err(|e| AppError::Other(e.to_string()))?;
    let sig = signer.sign_message_sync(&payload).map_err(|e| AppError::Other(format!("Signatur fehlgeschlagen: {e}")))?;
    Ok(format!("{PREFIX}{}.{}", URL_SAFE_NO_PAD.encode(&payload), URL_SAFE_NO_PAD.encode(sig.as_bytes())))
}

pub fn verify(token: &str, issuer: Address) -> Result<License> {
    let bad = || AppError::Invalid("Kein gültiger LTX-Pro-Lizenzschlüssel".into());
    let t: String = token.chars().filter(|c| !c.is_whitespace()).collect();
    let body = t.strip_prefix(PREFIX).ok_or_else(bad)?;
    let (p, s) = body.split_once('.').ok_or_else(bad)?;
    let payload = URL_SAFE_NO_PAD.decode(p).map_err(|_| bad())?;
    let raw = URL_SAFE_NO_PAD.decode(s).map_err(|_| bad())?;
    let sig = Signature::from_raw(&raw).map_err(|_| bad())?;
    let signer = sig.recover_address_from_msg(&payload).map_err(|_| bad())?;
    if issuer == Address::ZERO || signer != issuer {
        return Err(AppError::Invalid("Lizenz stammt nicht vom LTX-Aussteller".into()));
    }
    let l: License = serde_json::from_slice(&payload).map_err(|_| bad())?;
    if l.product != PRODUCT || l.v != 1 || l.id.trim().is_empty() || l.name.trim().is_empty() {
        return Err(bad());
    }
    if l.expires.is_some_and(|e| e <= l.issued) {
        return Err(bad());
    }
    Ok(l)
}

pub fn state_at(l: Option<&License>, now: i64) -> LicenseState {
    match l {
        None => LicenseState::None,
        Some(l) if l.expires.is_some_and(|e| now >= e) => LicenseState::Expired,
        Some(_) => LicenseState::Valid,
    }
}

pub fn status() -> LicenseStatus {
    let c = CURRENT.read();
    let state = match (&c.license, &c.error) {
        (None, Some(_)) => LicenseState::Invalid,
        (l, _) => state_at(l.as_ref(), now_ms()),
    };
    let l = c.license.as_ref();
    LicenseStatus {
        state,
        name: l.map(|l| l.name.clone()),
        id: l.map(|l| l.id.clone()),
        issued: l.map(|l| l.issued),
        expires: l.and_then(|l| l.expires),
        error: c.error.clone(),
    }
}

pub fn active() -> bool {
    status().active()
}

pub fn require() -> Result<()> {
    if active() {
        Ok(())
    } else {
        Err(AppError::NotPermitted(PRO_MSG.into()))
    }
}

pub fn uses_pro(d: &OrderDraft) -> bool {
    d.stop_mode == Some(StopMode::Stealth) || d.auto.is_some() || d.targets.as_ref().is_some_and(|t| !t.is_empty())
}

pub fn check_draft(d: &OrderDraft) -> Result<()> {
    if uses_pro(d) {
        require()?;
    }
    Ok(())
}

pub fn gated(cmd: &str) -> bool {
    GATED.contains(&cmd)
}

fn entry() -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, "pro").map_err(|e| AppError::Keychain(e.to_string()))
}

fn set(license: Option<License>, error: Option<String>) {
    *CURRENT.write() = Current { license, error };
}

pub fn init() {
    match entry().and_then(|e| e.get_password().map_err(|e| AppError::Keychain(e.to_string()))) {
        Ok(token) => match verify(&token, issuer()) {
            Ok(l) => set(Some(l), None),
            Err(e) => set(None, Some(e.to_string())),
        },
        Err(_) => set(None, None),
    }
}

pub fn install(token: &str) -> Result<LicenseStatus> {
    let l = verify(token, issuer())?;
    if state_at(Some(&l), now_ms()) == LicenseState::Expired {
        return Err(AppError::Invalid("Diese Lizenz ist abgelaufen".into()));
    }
    let clean: String = token.chars().filter(|c| !c.is_whitespace()).collect();
    entry()?.set_password(&clean).map_err(|e| AppError::Keychain(e.to_string()))?;
    set(Some(l), None);
    Ok(status())
}

pub fn install_from_clipboard() -> Result<LicenseStatus> {
    let out = std::process::Command::new("/usr/bin/pbpaste")
        .output()
        .map_err(|e| AppError::Other(format!("Zwischenablage nicht lesbar: {e}")))?;
    install(&String::from_utf8_lossy(&out.stdout))
}

pub fn remove() -> Result<LicenseStatus> {
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {}
        Err(e) => return Err(AppError::Keychain(e.to_string())),
    }
    set(None, None);
    Ok(status())
}

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last: Option<LicenseStatus> = None;
        loop {
            let now = status();
            let st = app.state::<AppState>();
            if last.as_ref() != Some(&now) {
                st.hub.emit(AppEvent::License(now.clone()));
            }
            if !now.active() {
                let was_active = last.as_ref().is_some_and(|l| l.active());
                deactivate(&st, was_active).await;
            }
            last = Some(now);
            tokio::time::sleep(std::time::Duration::from_secs(CHECK_SECS)).await;
        }
    });
}

pub fn changed(app: &AppHandle) {
    app.state::<AppState>().hub.emit(AppEvent::License(status()));
}

async fn deactivate(st: &AppState, announce: bool) {
    let mut done = Vec::new();
    if let Some(pro) = crate::pro::get() {
        if pro.has_stealth() {
            let (ok, errors) = pro.materialize_all(st, "Pro-Lizenz nicht aktiv").await;
            if ok > 0 {
                done.push(format!("{ok} Stealth-Stops an die Börse gelegt"));
            }
            if !errors.is_empty() && (announce || ok > 0) {
                done.push(format!("Stealth-Stops weiter lokal überwacht: {}", errors.join("; ")));
            }
        }
    }
    if let Some(algo) = crate::algo::get() {
        let ids: Vec<i64> = algo.state(st).algos.iter().filter(|a| a.status.open() && a.status != crate::types::AlgoStatus::Paused).map(|a| a.id).collect();
        let mut paused = 0;
        for id in ids {
            if algo.pause(st, id).await.is_ok() {
                paused += 1;
            }
        }
        if paused > 0 {
            done.push(format!("{paused} Algo-Aufträge pausiert"));
        }
    }
    if announce || !done.is_empty() {
        let body = if done.is_empty() { "Pro-Funktionen sind gesperrt.".to_string() } else { format!("Pro-Funktionen sind gesperrt. {}.", done.join(". ")) };
        st.hub.emit(AppEvent::Notice(Notice { level: NoticeLevel::Warning, title: "Pro-Lizenz nicht aktiv".into(), body }));
    }
}
