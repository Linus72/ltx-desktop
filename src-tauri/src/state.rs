use crate::account::AccountManager;
use crate::core::Core;
use crate::db::Db;
use crate::hub::Hub;
use crate::market::feed::{FeedParams, FeedShared};
use crate::types::Settings;
use parking_lot::{Mutex, RwLock};
use std::collections::HashMap;
use std::sync::atomic::AtomicU32;
use std::sync::Arc;
use tokio::sync::watch;

pub struct FeedHandle {
    pub market_id: String,
    pub task: tokio::task::JoinHandle<()>,
    pub params: watch::Sender<FeedParams>,
    pub shared: Arc<FeedShared>,
}

pub struct AppState {
    pub app: tauri::AppHandle,
    pub db: Arc<Db>,
    pub hub: Arc<Hub>,
    pub core: RwLock<Arc<Core>>,
    pub feeds: Mutex<HashMap<u32, FeedHandle>>,
    pub next_id: AtomicU32,
    pub settings: RwLock<Settings>,
    pub accounts: Arc<AccountManager>,
    pub deadman: Mutex<Option<tokio::task::JoinHandle<()>>>,
    pub user_signer: Arc<crate::trading::user_actions::UserSigner>,
    pub bridge_cancel: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
}

impl AppState {
    pub fn core(&self) -> Arc<Core> {
        self.core.read().clone()
    }

    pub fn settings(&self) -> Settings {
        self.settings.read().clone()
    }

    pub fn feed_for(&self, market_id: &str) -> Option<Arc<FeedShared>> {
        self.feeds.lock().values().find(|f| f.market_id == market_id).map(|f| f.shared.clone())
    }
}
