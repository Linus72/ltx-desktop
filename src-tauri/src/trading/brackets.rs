use super::exec::{self, Env, PendingTps};
use crate::state::AppState;
use crate::tr;
use crate::types::{AppEvent, Notice, NoticeLevel};
use rust_decimal::Decimal;
use std::time::Duration;
use tauri::{AppHandle, Manager};

pub fn watch(app: AppHandle, plan: PendingTps) {
    tauri::async_runtime::spawn(async move {
        let mut seen = false;
        let mut idle = 0u32;
        let mut last = Decimal::ZERO;
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let state = app.state::<AppState>();
            let core = state.core();
            let same_user = state.accounts.active().map(|a| a.user).as_deref() == Some(plan.user.as_str());
            if core.hl.network() != plan.net || !same_user {
                return;
            }
            let (open, filled) = {
                let snap = state.accounts.snapshot.read();
                (
                    snap.open_orders.iter().any(|o| o.oid == plan.oid),
                    snap.fills.iter().filter(|f| f.oid == plan.oid).map(|f| f.sz).sum::<Decimal>(),
                )
            };
            if open {
                seen = true;
                idle = 0;
                continue;
            }
            if filled.is_zero() {
                idle += 1;
                if (seen && idle >= 5) || idle >= 120 {
                    return;
                }
                continue;
            }
            if filled != last {
                last = filled;
                continue;
            }
            let Some(m) = core.universe.market(&plan.market_id) else { return };
            let settings = state.settings();
            let env = Env { hl: &core.hl, uni: &core.universe, acc: &state.accounts, settings: &settings, book: None };
            let (level, body) = match exec::send_tp_levels(&env, &m, plan.is_long, filled, &plan.levels).await {
                Ok(r) if r.ok => (NoticeLevel::Success, tr!("{}: Order ausgeführt, {} TPs gesetzt", m.display, plan.levels.len())),
                Ok(r) => (NoticeLevel::Error, tr!("{}: TPs nicht gesetzt: {}", m.display, r.message)),
                Err(e) => (NoticeLevel::Error, tr!("{}: TPs nicht gesetzt: {}", m.display, e)),
            };
            state.hub.emit(AppEvent::Notice(Notice { level, title: tr!("Take Profits"), body }));
            return;
        }
    });
}
