use serde::{Deserialize, Serialize};
use ts_rs::TS;

use std::sync::atomic::{AtomicBool, Ordering};

static MAINNET_UNLOCKED: AtomicBool = AtomicBool::new(false);

pub fn mainnet_unlocked() -> bool {
    MAINNET_UNLOCKED.load(Ordering::SeqCst)
}

pub fn set_mainnet_unlocked(v: bool) {
    MAINNET_UNLOCKED.store(v, Ordering::SeqCst);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "lowercase")]
pub enum Network {
    #[default]
    Testnet,
    Mainnet,
}

impl Network {
    pub fn api_base(self) -> &'static str {
        match self {
            Network::Mainnet => "https://api.hyperliquid.xyz",
            Network::Testnet => "https://api.hyperliquid-testnet.xyz",
        }
    }
    pub fn info_url(self) -> String {
        format!("{}/info", self.api_base())
    }
    pub fn exchange_url(self) -> String {
        format!("{}/exchange", self.api_base())
    }
    pub fn host(self) -> &'static str {
        match self {
            Network::Mainnet => "api.hyperliquid.xyz",
            Network::Testnet => "api.hyperliquid-testnet.xyz",
        }
    }
    pub fn ws_url(self) -> &'static str {
        match self {
            Network::Mainnet => "wss://api.hyperliquid.xyz/ws",
            Network::Testnet => "wss://api.hyperliquid-testnet.xyz/ws",
        }
    }
    pub fn is_mainnet(self) -> bool {
        matches!(self, Network::Mainnet)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Network::Mainnet => "mainnet",
            Network::Testnet => "testnet",
        }
    }
}
