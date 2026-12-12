use super::{AccountSnapshot, ConnectionInfo, Fill, MarketCtx, ProState, UniverseDiff};
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub level: NoticeLevel,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum NoticeLevel {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate {
        #[ts(type = "number")]
        at: i64,
    },
    Downloading { version: String, progress: Option<u8> },
    Ready { version: String },
    Failed { message: String },
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "type", content = "data", rename_all = "camelCase")]
pub enum AppEvent {
    Connection(ConnectionInfo),
    Ctxs(Vec<(String, MarketCtx)>),
    UniverseChanged(UniverseDiff),
    Notice(Notice),
    Account(Box<AccountSnapshot>),
    Fills(Vec<Fill>),
    AlertsChanged,
    RiskChanged,
    JournalChanged,
    Update(UpdateStatus),
    /// Positionspläne, Schutzstatus und Verbindungsausfall.
    Pro(Box<ProState>),
    Algo(Box<super::AlgoState>),
    /// Alarm mit Ton (zusätzlich zur Mitteilung).
    Alarm(Notice),
    Locked(bool),
    License(super::LicenseStatus),
}
