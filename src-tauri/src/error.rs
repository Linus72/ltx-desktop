use crate::tr;
use serde::Serialize;
use std::fmt;

#[derive(Debug)]
pub enum AppError {
    Http(reqwest::Error),
    Ws(String),
    Decode(serde_json::Error),
    Db(rusqlite::Error),
    Keychain(String),
    Signing(String),
    Risk(String),
    Exchange(String),
    UnknownMarket(String),
    NoAccount,
    NotPermitted(String),
    Invalid(String),
    RateLimited,
    Other(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            AppError::Http(e) => tr!("Netzwerkfehler: {}", e),
            AppError::Ws(m) => tr!("WebSocket-Fehler: {}", m),
            AppError::Decode(e) => tr!("Antwort nicht lesbar: {}", e),
            AppError::Db(e) => tr!("Datenbankfehler: {}", e),
            AppError::Keychain(m) => tr!("Keychain-Fehler: {}", m),
            AppError::Signing(m) => tr!("Signaturfehler: {}", m),
            AppError::Risk(m) => tr!("Risiko-Prüfung: {}", m),
            AppError::Exchange(m) => tr!("Börse meldet: {}", m),
            AppError::UnknownMarket(m) => tr!("Markt nicht gefunden: {}", m),
            AppError::NoAccount => tr!("Kein Konto aktiv"),
            AppError::NotPermitted(m) => tr!("Aktion im aktuellen Wallet-Modus nicht erlaubt: {}", m),
            AppError::Invalid(m) => tr!("Ungültige Eingabe: {}", m),
            AppError::RateLimited => tr!("Rate-Limit erreicht, bitte kurz warten"),
            AppError::Other(m) => m.clone(),
        };
        f.write_str(&s)
    }
}

impl std::error::Error for AppError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AppError::Http(e) => Some(e),
            AppError::Decode(e) => Some(e),
            AppError::Db(e) => Some(e),
            _ => None,
        }
    }
}

impl From<reqwest::Error> for AppError {
    fn from(e: reqwest::Error) -> Self {
        AppError::Http(e)
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::Decode(e)
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        AppError::Db(e)
    }
}

pub type Result<T> = std::result::Result<T, AppError>;

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl From<rust_decimal::Error> for AppError {
    fn from(e: rust_decimal::Error) -> Self {
        AppError::Invalid(e.to_string())
    }
}
