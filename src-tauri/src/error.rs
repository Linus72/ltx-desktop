use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Netzwerkfehler: {0}")]
    Http(#[from] reqwest::Error),
    #[error("WebSocket-Fehler: {0}")]
    Ws(String),
    #[error("Antwort nicht lesbar: {0}")]
    Decode(#[from] serde_json::Error),
    #[error("Datenbankfehler: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("Keychain-Fehler: {0}")]
    Keychain(String),
    #[error("Signaturfehler: {0}")]
    Signing(String),
    #[error("Risiko-Prüfung: {0}")]
    Risk(String),
    #[error("Börse meldet: {0}")]
    Exchange(String),
    #[error("Markt nicht gefunden: {0}")]
    UnknownMarket(String),
    #[error("Kein Konto aktiv")]
    NoAccount,
    #[error("Aktion im aktuellen Wallet-Modus nicht erlaubt: {0}")]
    NotPermitted(String),
    #[error("Ungültige Eingabe: {0}")]
    Invalid(String),
    #[error("Rate-Limit erreicht, bitte kurz warten")]
    RateLimited,
    #[error("{0}")]
    Other(String),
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
