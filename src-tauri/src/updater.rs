use crate::hub::Hub;
use crate::market::universe::now_ms;
use crate::tr;
use crate::state::AppState;
use crate::types::{AppEvent, Notice, NoticeLevel, UpdateStatus};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::LazyLock;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::UpdaterExt;

const FIRST_CHECK: Duration = Duration::from_secs(20);
const INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

static STATUS: LazyLock<Mutex<UpdateStatus>> = LazyLock::new(|| Mutex::new(UpdateStatus::Idle));
static BUSY: AtomicBool = AtomicBool::new(false);

pub fn status() -> UpdateStatus {
    STATUS.lock().clone()
}

fn ready() -> bool {
    matches!(*STATUS.lock(), UpdateStatus::Ready { .. })
}

fn set(hub: &Hub, s: UpdateStatus) {
    *STATUS.lock() = s.clone();
    hub.emit(AppEvent::Update(s));
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        while !app.state::<AppState>().settings().risk_notice_accepted {
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        loop {
            if app.state::<AppState>().settings().auto_update {
                run(&app).await;
            }
            if ready() {
                break;
            }
            tokio::time::sleep(INTERVAL).await;
        }
    });
}

pub async fn run(app: &AppHandle) {
    if ready() || BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let hub = app.state::<AppState>().hub.clone();
    set(&hub, UpdateStatus::Checking);
    match install(app, &hub).await {
        Ok(Some(version)) => {
            tracing::info!(%version, "Update installiert");
            hub.emit(AppEvent::Notice(Notice {
                level: NoticeLevel::Success,
                title: tr!("Update {} installiert", version),
                body: tr!("Die neue Version ist aktiv, sobald du LTX neu startest."),
            }));
            set(&hub, UpdateStatus::Ready { version });
        }
        Ok(None) => set(&hub, UpdateStatus::UpToDate { at: now_ms() }),
        Err(e) => {
            tracing::warn!(error = %e, "Update fehlgeschlagen");
            set(&hub, UpdateStatus::Failed { message: tr!("Update fehlgeschlagen: {}", e) });
        }
    }
    BUSY.store(false, Ordering::SeqCst);
}

async fn install(app: &AppHandle, hub: &Hub) -> tauri_plugin_updater::Result<Option<String>> {
    let Some(update) = app.updater()?.check().await? else {
        return Ok(None);
    };
    let version = update.version.clone();
    set(hub, UpdateStatus::Downloading { version: version.clone(), progress: None });
    let mut done: u64 = 0;
    let mut shown: Option<u8> = None;
    update
        .download_and_install(
            |chunk, total| {
                done += chunk as u64;
                if let Some(total) = total.filter(|t| *t > 0) {
                    let pct = (done.saturating_mul(100) / total).min(100) as u8;
                    if shown.is_none_or(|s| pct >= s.saturating_add(5)) {
                        shown = Some(pct);
                        set(hub, UpdateStatus::Downloading { version: version.clone(), progress: Some(pct) });
                    }
                }
            },
            || {},
        )
        .await?;
    Ok(Some(version))
}
