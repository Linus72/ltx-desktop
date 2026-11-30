use super::{AccountSnapshot, ConnectionInfo, Fill, MarketCtx, UniverseDiff};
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
}
