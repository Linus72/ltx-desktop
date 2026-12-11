use crate::tr;
use crate::error::{AppError, Result};
use alloy::signers::local::PrivateKeySigner;

const SERVICE: &str = "com.ltx.terminal.agent";

fn entry(agent_address: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, &agent_address.to_lowercase()).map_err(|e| AppError::Keychain(e.to_string()))
}

pub fn store(signer: &PrivateKeySigner) -> Result<()> {
    let addr = format!("{:#x}", signer.address());
    let key = hex::encode(signer.to_bytes());
    entry(&addr)?.set_password(&key).map_err(|e| AppError::Keychain(e.to_string()))
}

pub fn load(agent_address: &str) -> Result<PrivateKeySigner> {
    let key = entry(agent_address)?.get_password().map_err(|e| AppError::Keychain(e.to_string()))?;
    parse_key(&key)
}

pub fn delete(agent_address: &str) -> Result<()> {
    match entry(agent_address)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(AppError::Keychain(e.to_string())),
    }
}

pub fn parse_key(s: &str) -> Result<PrivateKeySigner> {
    let t = s.trim().trim_start_matches("0x");
    if t.len() != 64 || !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::Invalid(tr!("Kein gültiger Private Key (64 Hex-Zeichen erwartet)")));
    }
    t.parse::<PrivateKeySigner>().map_err(|_| AppError::Invalid(tr!("Private Key ungültig")))
}

pub fn read_clipboard_key() -> Result<PrivateKeySigner> {
    let out = std::process::Command::new("/usr/bin/pbpaste")
        .output()
        .map_err(|e| AppError::Other(tr!("Zwischenablage nicht lesbar: {}", e)))?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let signer = parse_key(&text);
    let _ = std::process::Command::new("/usr/bin/pbcopy").stdin(std::process::Stdio::null()).status();
    signer
}

const TELEGRAM: &str = "com.ltx.terminal.telegram";

fn telegram_entry() -> Result<keyring::Entry> {
    keyring::Entry::new(TELEGRAM, "bot").map_err(|e| AppError::Keychain(e.to_string()))
}

pub fn parse_bot_token(s: &str) -> Result<String> {
    let t = s.trim();
    let ok = t.split_once(':').map(|(id, rest)| {
        !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) && rest.len() >= 30 && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    });
    if ok != Some(true) {
        return Err(AppError::Invalid("Kein Bot-Token in der Zwischenablage (Format 123456:ABC…)".into()));
    }
    Ok(t.to_string())
}

pub fn read_clipboard_bot_token() -> Result<String> {
    let out = std::process::Command::new("/usr/bin/pbpaste")
        .output()
        .map_err(|e| AppError::Other(format!("Zwischenablage nicht lesbar: {e}")))?;
    let token = parse_bot_token(&String::from_utf8_lossy(&out.stdout));
    let _ = std::process::Command::new("/usr/bin/pbcopy").stdin(std::process::Stdio::null()).status();
    token
}

pub fn telegram_store(token: &str) -> Result<()> {
    telegram_entry()?.set_password(token).map_err(|e| AppError::Keychain(e.to_string()))
}

pub fn telegram_load() -> Result<String> {
    telegram_entry()?.get_password().map_err(|e| AppError::Keychain(e.to_string()))
}

pub fn telegram_has() -> bool {
    telegram_load().is_ok()
}

pub fn telegram_delete() -> Result<()> {
    match telegram_entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(AppError::Keychain(e.to_string())),
    }
}

