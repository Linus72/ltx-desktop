use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub struct TelegramStatus {
    pub has_token: bool,
    pub bot_name: Option<String>,
    pub polling: bool,
    #[ts(type = "number | null")]
    pub last_ok: Option<i64>,
    pub last_error: Option<String>,
    #[ts(type = "number | null")]
    pub foreign_chat_id: Option<i64>,
    pub foreign_chat_name: Option<String>,
}
