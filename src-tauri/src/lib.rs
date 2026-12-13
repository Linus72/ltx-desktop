pub mod account;
pub mod arbitrum;
pub mod bindings;
mod bridge;
mod commands;
mod dock;
mod core;
pub mod db;
pub mod dns;
pub mod error;
pub mod exchange;
pub mod hl;
mod hub;
pub mod i18n;
mod i18n_en;
pub mod journal;
pub mod keys;
pub mod license;
pub mod ledger;
mod logging;
pub mod market;
pub mod network;
mod notify;
pub mod power;
pub mod algo;
pub mod applock;
pub mod auth;
pub mod calendar;
pub mod outcome;
pub mod plugins;
pub mod remote;
pub mod report;
pub mod sessions;
pub mod pro;
pub mod screener;
mod state;
pub mod trading;
pub mod types;
mod updater;

use parking_lot::{Mutex, RwLock};
use state::AppState;
use std::collections::HashMap;
use std::sync::atomic::AtomicU32;
use std::sync::Arc;
use tauri::Manager;

pub fn run() {
    let _ = rustls::crypto::ring::default_provider().install_default();

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let log_dir = app.path().app_log_dir()?;
            if let Some(guard) = logging::init(&log_dir) {
                Box::leak(Box::new(guard));
            }
            let data_dir = app.path().app_data_dir()?;
            let db = Arc::new(db::Db::open(&data_dir.join("ltx.sqlite"))?);
            sessions::init(&data_dir);
            report::init(db.clone());
            plugins::init(&data_dir, db.clone());
            let mut settings: types::Settings = db.get("settings").ok().flatten().unwrap_or_default();
            network::set_mainnet_unlocked(settings.mainnet_unlocked);
            dns::set_enabled(settings.dns_over_https);
            i18n::set_english(settings.language != "de");
            license::init();
            if settings.network == network::Network::Mainnet && !network::mainnet_unlocked() {
                settings.network = network::Network::Testnet;
            }
            let hub = Arc::new(hub::Hub::default());
            trading::guard::init(db.clone(), hub.clone());
            journal::init(db.clone(), hub.clone());
            let pro_engine = pro::init(db.clone(), hub.clone());
            let screener = screener::init(db.clone());
            let algos = algo::init(db.clone(), hub.clone());
            let net = settings.network;
            let core = tauri::async_runtime::block_on(async {
                core::Core::start(net, db.clone(), hub.clone(), handle.clone())
            });
            let accounts = Arc::new(account::AccountManager::new(db.clone(), hub.clone(), Some(handle.clone())));
            {
                let (hl, uni) = (core.hl.clone(), core.universe.clone());
                let acc = accounts.clone();
                tauri::async_runtime::spawn(async move {
                    for _ in 0..50 {
                        if uni.state.read().updated_at > 0 || !uni.state.read().stored.is_empty() { break; }
                        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    }
                    acc.restore(hl, uni);
                });
            }
            commands::spawn_session_reports(accounts.clone(), db.clone(), hub.clone());
            tracing::info!(net = net.as_str(), "LTX gestartet");
            app.manage(AppState {
                app: handle,
                db,
                hub,
                core: RwLock::new(core),
                feeds: Mutex::new(HashMap::new()),
                next_id: AtomicU32::new(1),
                settings: RwLock::new(settings),
                accounts,
                deadman: Mutex::new(None),
                user_signer: Default::default(),
                bridge_cancel: Mutex::new(None),
            });
            pro_engine.start(app.handle().clone());
            power::watch_sleep();
            screener.start(app.handle().clone());
            algos.start(app.handle().clone());
            remote::init().start(app.handle().clone());
            applock::start(app.handle().clone());
            license::start(app.handle().clone());
            let st = app.state::<AppState>();
            if let Some(accent) = st.settings().accent {
                dock::apply(app.handle(), Some(&accent));
            }
            if let Some(secs) = st.settings().dead_man_secs {
                tauri::async_runtime::block_on(async { commands::start_dead_man(&st, Some(secs)) });
            }
            updater::spawn(app.handle().clone());
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol(plugins::SCHEME, |_ctx, req, responder| {
            tauri::async_runtime::spawn_blocking(move || responder.respond(plugins::respond(&req)));
        })
        .invoke_handler({
            let handler: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
            commands::app_events,
            commands::reconnect,
            commands::get_universe,
            commands::refresh_universe,
            commands::get_ctxs,
            commands::set_favorite,
            commands::get_intervals,
            commands::get_candles,
            commands::subscribe_market,
            commands::update_market,
            commands::unsubscribe_market,
            commands::get_settings,
            commands::save_settings,
            commands::set_language,
            commands::update_status,
            commands::check_update,
            commands::restart_app,
            commands::set_mainnet_unlocked,
            commands::get_kv,
            commands::set_kv,
            commands::clear_cache,
            commands::preview_order,
            commands::book_steps,
            commands::list_accounts,
            commands::add_watch_account,
            commands::import_api_wallet,
            commands::wc_prepare_agent,
            commands::wc_finish_agent,
            commands::remove_account,
            commands::activate_account,
            commands::deactivate_account,
            commands::refresh_sub_accounts,
            commands::get_account,
            commands::set_active_coin,
            commands::order_history,
            commands::place_order,
            commands::cancel_orders,
            commands::cancel_all,
            commands::modify_order,
            commands::set_leverage,
            commands::adjust_margin,
            commands::close_position,
            commands::reverse_position,
            commands::set_position_tpsl,
            commands::twap_cancel,
            commands::kill_switch,
            commands::set_dead_man,
            commands::preview_tpsl,
            commands::preview_close,
            commands::compute_indicators,
            commands::list_alerts,
            commands::add_alert,
            commands::delete_alert,
            commands::get_portfolio,
            commands::fills_history,
            commands::user_funding_history,
            commands::ledger_history,
            commands::twap_history,
            commands::funding_rates,
            commands::funding_history,
            commands::export_csv,
            commands::prepare_user_action,
            commands::submit_user_action,
            commands::deposit_tx,
            commands::list_vaults,
            commands::vault_details,
            commands::staking_state,
            commands::phantom_connect,
            commands::phantom_user_action,
            commands::phantom_cancel,
            commands::ledger_connect,
            commands::risk_rules,
            commands::risk_set_rules,
            commands::risk_status,
            commands::risk_set_checklist,
            commands::risk_size,
            commands::journal_trades,
            commands::journal_stats,
            commands::journal_update,
            commands::journal_snapshot,
            commands::journal_setups,
            commands::journal_setup_add,
            commands::journal_setup_rename,
            commands::journal_export,
            commands::journal_report,
            commands::ledger_address,
            commands::ledger_user_action,
            commands::ledger_deposit,
            commands::apply_app_icon,
            commands::pro_state,
            commands::pro_materialize,
            commands::pro_templates,
            commands::pro_template_save,
            commands::pro_template_delete,
            commands::pro_set_auto,
            commands::screener_filters,
            commands::screener_save_filter,
            commands::screener_delete_filter,
            commands::screener_set_alarm,
            commands::screener_open,
            commands::screener_close,
            commands::algo_state,
            commands::algo_submit,
            commands::algo_pause,
            commands::algo_resume,
            commands::algo_cancel,
            commands::pair_quote,
            commands::pair_ratio,
            commands::pair_open,
            commands::pair_close,
            commands::carry_markets,
            commands::carry_quote,
            commands::sessions_get,
            commands::sessions_save,
            commands::market_hours,
            commands::calendar_list,
            commands::calendar_add,
            commands::calendar_delete,
            commands::calendar_import,
            commands::outcomes,
            commands::exec_report,
            commands::portfolio_risk,
            commands::tax_export,
            commands::telegram_status,
            commands::telegram_set_token,
            commands::telegram_delete_token,
            commands::telegram_test,
            commands::app_lock_state,
            commands::app_unlock,
            commands::app_lock_now,
            commands::app_activity,
            commands::plugin_state,
            commands::plugin_set_enabled,
            commands::plugin_remove,
            commands::plugin_inspect,
            commands::plugin_install,
            commands::license_status,
            commands::license_install,
            commands::license_remove,
        ];
            move |invoke: tauri::ipc::Invoke<tauri::Wry>| {
                let origin = invoke.message.headers().get("Origin").and_then(|v| v.to_str().ok()).unwrap_or("");
                if origin == "null" || origin.starts_with("ltxplugin:") {
                    invoke.resolver.reject(i18n::text("Plugins haben keinen Zugriff auf LTX-Befehle"));
                    return true;
                }
                if !applock::allowed(invoke.message.command()) {
                    invoke.resolver.reject(i18n::text(applock::LOCKED_MSG));
                    return true;
                }
                if license::gated(invoke.message.command()) && !license::active() {
                    invoke.resolver.reject(i18n::text(license::PRO_MSG));
                    return true;
                }
                handler(invoke)
            }
        })
        .build(tauri::generate_context!())
        .expect("LTX konnte nicht gestartet werden")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                let Some(e) = pro::get() else { return };
                if e.exit_ready() {
                    return;
                }
                api.prevent_exit();
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    e.materialize_on_exit().await;
                    app.exit(0);
                });
            }
        });
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod risk_tests;
#[cfg(test)]
mod pro_tests;
