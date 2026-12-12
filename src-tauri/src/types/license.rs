use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LicenseState {
    None,
    Valid,
    Expired,
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LicenseStatus {
    pub state: LicenseState,
    pub name: Option<String>,
    pub id: Option<String>,
    #[ts(type = "number | null")]
    pub issued: Option<i64>,
    #[ts(type = "number | null")]
    pub expires: Option<i64>,
    pub error: Option<String>,
}

impl LicenseStatus {
    pub fn active(&self) -> bool {
        self.state == LicenseState::Valid
    }
}
