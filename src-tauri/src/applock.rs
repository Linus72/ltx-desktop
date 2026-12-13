use crate::error::Result;
use crate::market::universe::now_ms;
use crate::state::AppState;
use crate::types::AppEvent;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Manager};

pub const LOCKED_MSG: &str = "LTX ist gesperrt. Mit Touch ID entsperren.";
const OPEN: &[&str] = &["app_lock_state", "app_unlock", "app_activity"];
const KEY: &str = "app_locked";

static LOCKED: AtomicBool = AtomicBool::new(false);
static LAST: AtomicI64 = AtomicI64::new(0);

pub fn locked() -> bool {
    LOCKED.load(Ordering::SeqCst)
}

pub fn allowed(cmd: &str) -> bool {
    !locked() || OPEN.contains(&cmd)
}

pub fn touch() {
    if !locked() {
        LAST.store(now_ms(), Ordering::SeqCst);
    }
}

fn set(app: &AppHandle, on: bool) {
    if LOCKED.swap(on, Ordering::SeqCst) != on {
        tracing::info!(locked = on, "App-Sperre");
        let st = app.state::<AppState>();
        if let Err(e) = st.db.set(KEY, &on) {
            tracing::warn!(%e, "App-Sperre nicht gespeichert");
        }
        st.hub.emit(AppEvent::Locked(on));
    }
}

pub fn lock_now(app: &AppHandle) {
    set(app, true);
}

pub async fn unlock(app: &AppHandle) -> Result<()> {
    if !locked() {
        return Ok(());
    }
    crate::auth::verify(&crate::tr!("LTX entsperren")).await?;
    LAST.store(now_ms(), Ordering::SeqCst);
    set(app, false);
    Ok(())
}

pub fn start(app: AppHandle) {
    LAST.store(now_ms(), Ordering::SeqCst);
    if app.state::<AppState>().db.get::<bool>(KEY).ok().flatten().unwrap_or(false) {
        LOCKED.store(true, Ordering::SeqCst);
    }
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let mins = app.state::<AppState>().settings().security.lock_minutes;
            if mins == 0 || locked() {
                continue;
            }
            if now_ms() - LAST.load(Ordering::SeqCst) >= i64::from(mins) * 60_000 {
                set(&app, true);
            }
        }
    });
}
