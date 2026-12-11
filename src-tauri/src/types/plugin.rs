use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum PluginPermission {
    Candles,
    Ticker,
    Markets,
    Book,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum PluginKind {
    Indicator,
    Panel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api: u32,
    #[serde(rename = "type")]
    pub kind: PluginKind,
    pub entry: String,
    pub permissions: Vec<PluginPermission>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfo {
    pub folder: String,
    pub manifest: Option<PluginManifest>,
    pub enabled: bool,
    pub approved: Vec<PluginPermission>,
    pub needs_approval: bool,
    pub url: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PluginState {
    pub dir: String,
    pub plugins: Vec<PluginInfo>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PluginInspect {
    pub token: String,
    pub manifest: PluginManifest,
    pub files: u32,
    #[ts(type = "number")]
    pub bytes: u64,
    pub replaces: Option<String>,
}
