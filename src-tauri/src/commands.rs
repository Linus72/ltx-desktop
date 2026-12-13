use crate::tr;
use crate::core::Core;
use crate::error::{AppError, Result};
use crate::market::feed::{self, FeedParams, FeedShared};
use crate::market::universe::now_ms;
use crate::network::Network;
use crate::state::{AppState, FeedHandle};
use crate::trading::exec::{self, Env};
use crate::types::{AppEvent, Candle, MarketBatch, MarketCtx, OrderResult, Settings, Universe};
use rust_decimal::Decimal;
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::ipc::Channel;
use tauri::State;

type S<'a> = State<'a, AppState>;

#[tauri::command]
pub async fn app_events(state: S<'_>, on_event: Channel<AppEvent>) -> Result<()> {
    let info = state.core().ex.connection().borrow().clone();
    let _ = on_event.send(AppEvent::Connection(info));
    state.hub.replace(on_event);
    for (_, f) in state.feeds.lock().drain() {
        f.task.abort();
    }
    Ok(())
}

#[tauri::command]
pub fn reconnect(state: S<'_>) {
    state.core().ex.reconnect();
}

#[tauri::command]
pub async fn get_universe(state: S<'_>) -> Result<Universe> {
    let core = state.core();
    let favs: HashSet<String> = state.db.favorites(core.net)?.into_iter().collect();
    Ok(core.universe.snapshot(&favs))
}

#[tauri::command]
pub async fn refresh_universe(state: S<'_>) -> Result<Universe> {
    let core = state.core();
    let diff = core.universe.refresh(core.ex.as_ref(), &state.db).await?;
    if !diff.added.is_empty() || !diff.delisted.is_empty() {
        state.hub.emit(AppEvent::UniverseChanged(diff));
    }
    let favs: HashSet<String> = state.db.favorites(core.net)?.into_iter().collect();
    Ok(core.universe.snapshot(&favs))
}

#[tauri::command]
pub async fn get_ctxs(state: S<'_>) -> Result<Vec<(String, MarketCtx)>> {
    let core = state.core();
    let st = core.universe.state.read();
    Ok(st.ctxs.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
}

#[tauri::command]
pub async fn set_favorite(state: S<'_>, market_id: String, on: bool) -> Result<()> {
    state.db.set_favorite(state.core().net, &market_id, on)
}

#[tauri::command]
pub async fn get_intervals(state: S<'_>) -> Result<Vec<String>> {
    Ok(state.core().ex.intervals().iter().map(|s| s.to_string()).collect())
}

#[tauri::command]
pub async fn get_candles(
    state: S<'_>,
    market_id: String,
    interval: String,
    start: i64,
    end: Option<i64>,
    cached_only: Option<bool>,
) -> Result<Vec<Candle>> {
    let core = state.core();
    let m = core.universe.market(&market_id).ok_or_else(|| AppError::UnknownMarket(market_id.clone()))?;
    let end = end.unwrap_or_else(now_ms);
    if cached_only.unwrap_or(false) {
        return state.db.load_candles(core.net, &m.coin, &interval, start, end);
    }
    match core.ex.candles(&m.coin, &interval, start, end).await {
        Ok(list) => {
            let db = state.db.clone();
            let (net, coin, iv, l2) = (core.net, m.coin.clone(), interval.clone(), list.clone());
            tokio::task::spawn_blocking(move || {
                let _ = db.store_candles(net, &coin, &iv, &l2);
            });
            Ok(list)
        }
        Err(e) => {
            tracing::warn!(error = %e, "Kerzen aus API fehlgeschlagen, nutze Cache");
            state.db.load_candles(core.net, &m.coin, &interval, start, end)
        }
    }
}

#[tauri::command]
pub async fn subscribe_market(
    state: S<'_>,
    market_id: String,
    interval: Option<String>,
    depth: Option<u32>,
    step: Option<Decimal>,
    min_usd: Option<Decimal>,
    on_batch: Channel<MarketBatch>,
) -> Result<u32> {
    let core = state.core();
    let m = core.universe.market(&market_id).ok_or_else(|| AppError::UnknownMarket(market_id.clone()))?;
    let params = FeedParams {
        interval,
        depth: depth.unwrap_or(state.settings().book_depth) as usize,
        step: step.unwrap_or(Decimal::ZERO),
        min_usd: min_usd.unwrap_or_else(|| state.settings().tape_min_usd),
        flush: feed::flush_every(state.settings().feed_fps),
    };
    let (tx, rx) = tokio::sync::watch::channel(params);
    let shared = Arc::new(FeedShared::default());
    let task = feed::spawn(core.ex.clone(), m.coin.clone(), rx, shared.clone(), move |b| on_batch.send(b).is_ok());
    let id = state.next_id.fetch_add(1, Ordering::Relaxed);
    state.feeds.lock().insert(id, FeedHandle { market_id, task, params: tx, shared });
    Ok(id)
}

#[tauri::command]
pub async fn update_market(
    state: S<'_>,
    sub_id: u32,
    interval: Option<String>,
    depth: Option<u32>,
    step: Option<Decimal>,
    min_usd: Option<Decimal>,
) -> Result<()> {
    let feeds = state.feeds.lock();
    let f = feeds.get(&sub_id).ok_or_else(|| AppError::Invalid(tr!("Abo unbekannt")))?;
    f.params.send_modify(|p| {
        p.interval = interval;
        if let Some(d) = depth {
            p.depth = d as usize;
        }
        if let Some(s) = step {
            p.step = s;
        }
        if let Some(m) = min_usd {
            p.min_usd = m;
        }
    });
    Ok(())
}

#[tauri::command]
pub async fn unsubscribe_market(state: S<'_>, sub_id: u32) -> Result<()> {
    if let Some(f) = state.feeds.lock().remove(&sub_id) {
        f.task.abort();
    }
    Ok(())
}

#[tauri::command]
pub async fn get_settings(state: S<'_>) -> Result<Settings> {
    Ok(state.settings())
}

#[tauri::command]
pub async fn save_settings(state: S<'_>, settings: Settings) -> Result<Settings> {
    let mut s = settings;
    s.mainnet_unlocked = crate::network::mainnet_unlocked();
    if s.network == Network::Mainnet && !crate::network::mainnet_unlocked() {
        s.network = Network::Testnet;
    }
    let prev = state.settings();
    let mut why: Vec<&str> = Vec::new();
    if s.risk != prev.risk {
        why.push(crate::i18n::text("Risiko-Limits ändern"));
    }
    if s.security != prev.security {
        why.push(crate::i18n::text("Sicherheit ändern"));
    }
    if s.remote.chat_id != prev.remote.chat_id || (s.remote.telegram && !prev.remote.telegram) {
        why.push(crate::i18n::text("Fernbedienung ändern"));
    }
    if s.network == Network::Mainnet && prev.network != Network::Mainnet {
        why.push(crate::i18n::text("Auf Mainnet wechseln"));
    }
    if !why.is_empty() {
        crate::auth::verify(&why.join(", ")).await?;
    }
    let (prev_net, prev_fps, prev_doh) = {
        let p = state.settings.read();
        (p.network, p.feed_fps, p.dns_over_https)
    };
    state.db.set("settings", &s)?;
    *state.settings.write() = s.clone();
    if prev_fps != s.feed_fps {
        let flush = feed::flush_every(s.feed_fps);
        for f in state.feeds.lock().values() {
            f.params.send_modify(|p| p.flush = flush);
        }
    }
    if prev_doh != s.dns_over_https {
        crate::dns::set_enabled(s.dns_over_https);
        state.core().ex.reconnect();
    }
    if prev_net != s.network {
        switch_network(&state, s.network);
    }
    Ok(s)
}

#[tauri::command]
pub async fn set_mainnet_unlocked(state: S<'_>, unlock: bool, confirm: String) -> Result<Settings> {
    if unlock && confirm.trim() != "MAINNET" {
        return Err(AppError::Invalid(tr!("Zur Bestätigung MAINNET eintippen")));
    }
    if unlock {
        crate::auth::verify(&tr!("Mainnet freischalten")).await?;
    }
    let mut s = state.settings();
    s.mainnet_unlocked = unlock;
    let switch_back = !unlock && s.network == Network::Mainnet;
    if switch_back {
        s.network = Network::Testnet;
    }
    crate::network::set_mainnet_unlocked(unlock);
    state.db.set("settings", &s)?;
    *state.settings.write() = s.clone();
    tracing::warn!(unlock, "Mainnet-Freischaltung geändert");
    if switch_back {
        switch_network(&state, Network::Testnet);
    }
    Ok(s)
}

pub fn switch_network(state: &AppState, net: Network) {
    for (_, f) in state.feeds.lock().drain() {
        f.task.abort();
    }
    state.accounts.deactivate();
    let new_core = Core::start(net, state.db.clone(), state.hub.clone(), state.app.clone());
    let old = std::mem::replace(&mut *state.core.write(), new_core);
    old.stop();
    let core = state.core();
    let acc = state.accounts.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        acc.restore(core.hl.clone(), core.universe.clone());
    });
}

#[tauri::command]
pub async fn get_kv(state: S<'_>, key: String) -> Result<Option<serde_json::Value>> {
    state.db.get(&format!("ui:{key}"))
}

#[tauri::command]
pub async fn set_kv(state: S<'_>, key: String, value: serde_json::Value) -> Result<()> {
    state.db.set(&format!("ui:{key}"), &value)
}

#[tauri::command]
pub async fn clear_cache(state: S<'_>) -> Result<()> {
    state.db.clear_candles()
}

#[tauri::command]
pub async fn preview_order(state: S<'_>, draft: crate::types::OrderDraft) -> Result<crate::types::OrderPreview> {
    let core = state.core();
    let m = core.universe.market(&draft.market_id).ok_or_else(|| AppError::UnknownMarket(draft.market_id.clone()))?;
    let book = book_of(&state, &m.id);
    let settings = state.settings();
    let snap = state.accounts.snapshot.read().clone();
    let env = Env { hl: &core.hl, uni: &core.universe, acc: &state.accounts, settings: &settings, book: book.as_ref() };
    let inputs = exec::inputs(&env, &m, draft.side, &snap);
    Ok(crate::trading::preview::build(&draft, &inputs))
}

#[tauri::command]
pub fn preview_tpsl(
    state: S<'_>,
    market_id: String,
    tp: Option<Decimal>,
    sl: Option<Decimal>,
    tps: Option<Vec<crate::types::TpLevel>>,
) -> Result<crate::types::TpslPreview> {
    use crate::market::rounding::round_px_nearest;
    use crate::trading::preview::{level_previews, levels_total, multi_tps, outcome, reward_risk, single_tp, split_tps, wrong_side};
    let multi = multi_tps(tps.as_deref());
    let tp = single_tp(tp, tps.as_deref());
    let core = state.core();
    let m = core.universe.market(&market_id).ok_or_else(|| AppError::UnknownMarket(market_id.clone()))?;
    let snap = state.accounts.snapshot.read();
    let p = snap
        .positions
        .iter()
        .find(|p| p.market_id == market_id)
        .ok_or_else(|| AppError::Invalid(crate::tr!("Keine offene Position in diesem Markt")))?;
    let mark = core.universe.ctx(&market_id).and_then(|c| c.mark_px).or(p.mark_px);
    let mut out = crate::types::TpslPreview {
        tp: tp.map(|x| round_px_nearest(&m, x)),
        sl: sl.map(|x| round_px_nearest(&m, x)),
        ..Default::default()
    };
    let margin = Some(p.margin_used);
    if let Some(entry) = p.entry_px {
        if let Some(x) = out.tp {
            let (pnl, roe) = outcome(entry, x, p.szi, margin);
            out.tp_pnl = Some(pnl);
            out.tp_roe = roe;
        }
        if let Some(x) = out.sl {
            let (pnl, roe) = outcome(entry, x, p.szi, margin);
            out.sl_pnl = Some(pnl);
            out.sl_roe = roe;
        }
        if let Some(levels) = &multi {
            let (legs, errors) = split_tps(&m, levels, p.size, p.is_long);
            out.errors.extend(errors);
            if let Some(mk) = mark {
                for l in &legs {
                    if wrong_side(l.px, mk, p.is_long) {
                        out.errors.push(crate::tr!("TP bei {} liegt auf der falschen Seite des aktuellen Preises und würde sofort auslösen", l.px));
                    }
                }
            }
            out.tp_levels = level_previews(&legs, entry, p.is_long, margin);
            (out.tp_pnl, out.tp_roe) = levels_total(&out.tp_levels);
        }
        out.reward_risk = reward_risk(out.tp_pnl, out.sl_pnl);
    }
    if let Some(mk) = mark {
        if let Some(x) = out.tp {
            if (p.is_long && x <= mk) || (!p.is_long && x >= mk) {
                out.errors.push(crate::tr!("Take-Profit liegt auf der falschen Seite des aktuellen Preises und würde sofort auslösen"));
            }
        }
        if let Some(x) = out.sl {
            if (p.is_long && x >= mk) || (!p.is_long && x <= mk) {
                out.errors.push(crate::tr!("Stop-Loss liegt auf der falschen Seite des aktuellen Preises und würde sofort auslösen"));
            }
        }
    }
    Ok(out)
}

#[tauri::command]
pub fn preview_close(state: S<'_>, market_id: String, pct: Decimal, limit_px: Option<Decimal>) -> Result<crate::types::ClosePreview> {
    use crate::market::rounding::round_px_nearest;
    use crate::trading::preview::outcome;
    let core = state.core();
    let m = core.universe.market(&market_id).ok_or_else(|| AppError::UnknownMarket(market_id.clone()))?;
    let snap = state.accounts.snapshot.read();
    let p = snap
        .positions
        .iter()
        .find(|p| p.market_id == market_id)
        .ok_or_else(|| AppError::Invalid(crate::tr!("Keine offene Position in diesem Markt")))?;
    let size = exec::close_size(&m, p.size, pct);
    let px = match limit_px {
        Some(x) => Some(round_px_nearest(&m, x)),
        None => core.universe.ctx(&market_id).and_then(|c| c.mark_px).or(p.mark_px),
    };
    let mut out = crate::types::ClosePreview { size, remaining: p.size - size, px, notional: px.map(|x| (x * size).round_dp(2)), ..Default::default() };
    if size.is_zero() {
        out.errors.push(crate::tr!("Größe zu klein"));
        return Ok(out);
    }
    if let (Some(entry), Some(x)) = (p.entry_px, px) {
        let szi = if p.is_long { size } else { -size };
        let margin = (!p.size.is_zero()).then(|| p.margin_used * size / p.size);
        let (pnl, roe) = outcome(entry, x, szi, margin);
        out.pnl = Some(pnl);
        out.roe = roe;
    }
    Ok(out)
}

fn book_of(state: &AppState, market_id: &str) -> Option<crate::market::book::OrderBook> {
    state.feed_for(market_id).map(|f| f.book.read().clone()).filter(|b| b.ready)
}

#[tauri::command]
pub async fn book_steps(state: S<'_>, market_id: String) -> Result<Vec<String>> {
    let core = state.core();
    let m = core.universe.market(&market_id).ok_or_else(|| AppError::UnknownMarket(market_id.clone()))?;
    let px = state
        .feed_for(&market_id)
        .and_then(|f| f.book.read().mid())
        .or_else(|| core.universe.ctx(&market_id).and_then(|c| c.mark_px.or(c.mid_px)))
        .unwrap_or(Decimal::ONE);
    Ok(crate::trading::preview::book_steps(&m, px).into_iter().map(|d| d.to_string()).collect())
}

use crate::types::{AccountInfo, AccountSnapshot, ActiveAccount, HistoricOrder, SignRequest, SubAccountInfo};

#[tauri::command]
pub async fn list_accounts(state: S<'_>) -> Result<Vec<AccountInfo>> {
    Ok(state.accounts.list(state.core().net))
}

#[tauri::command]
pub async fn add_watch_account(state: S<'_>, address: String, label: String) -> Result<AccountInfo> {
    state.accounts.add_watch(state.core().net, &address, &label)
}

#[tauri::command]
pub async fn import_api_wallet(state: S<'_>, main_address: String, label: String) -> Result<AccountInfo> {
    crate::auth::verify(&tr!("API-Wallet-Schlüssel hinzufügen")).await?;
    let core = state.core();
    state.accounts.import_api_wallet(&core.hl, &main_address, &label).await
}

#[tauri::command]
pub async fn wc_prepare_agent(state: S<'_>, main_address: String, chain_id: u64, label: String) -> Result<SignRequest> {
    crate::auth::verify(&tr!("Agent-Schlüssel anlegen")).await?;
    if state.settings().reown_project_id.as_deref().unwrap_or("").is_empty() {
        return Err(AppError::NotPermitted(tr!("WalletConnect braucht eine Reown-Project-ID in den Einstellungen")));
    }
    state.accounts.prepare_agent(state.core().net, &main_address, chain_id, &label, crate::types::WalletMode::WalletConnect)
}

#[tauri::command]
pub async fn wc_finish_agent(state: S<'_>, request_id: String, signature: String) -> Result<AccountInfo> {
    let core = state.core();
    state.accounts.finish_agent(&core.hl, &request_id, &signature).await
}

#[tauri::command]
pub async fn remove_account(state: S<'_>, id: String) -> Result<()> {
    let keyed = [Network::Testnet, Network::Mainnet]
        .into_iter()
        .any(|n| state.accounts.list(n).iter().any(|a| a.id == id && a.agent_address.is_some()));
    if keyed {
        crate::auth::verify(&tr!("Konto mit Schlüssel löschen")).await?;
    }
    state.accounts.remove(&id)
}

#[tauri::command]
pub async fn activate_account(state: S<'_>, id: String, sub_account: Option<String>) -> Result<ActiveAccount> {
    let core = state.core();
    state.accounts.activate(core.hl.clone(), core.universe.clone(), &id, sub_account)
}

#[tauri::command]
pub async fn deactivate_account(state: S<'_>) -> Result<()> {
    state.accounts.deactivate();
    Ok(())
}

#[tauri::command]
pub async fn refresh_sub_accounts(state: S<'_>, id: String) -> Result<Vec<SubAccountInfo>> {
    let core = state.core();
    state.accounts.refresh_sub_accounts(&core.hl, &id).await
}

#[tauri::command]
pub async fn get_account(state: S<'_>) -> Result<AccountSnapshot> {
    Ok(state.accounts.snapshot.read().clone())
}

#[tauri::command]
pub async fn set_active_coin(state: S<'_>, market_id: Option<String>) -> Result<()> {
    let coin = market_id.and_then(|id| state.core().universe.market(&id)).map(|m| m.coin);
    state.accounts.set_coin(coin);
    Ok(())
}

#[tauri::command]
pub async fn order_history(state: S<'_>) -> Result<Vec<HistoricOrder>> {
    let core = state.core();
    let user = state.accounts.active().ok_or(AppError::NoAccount)?.user;
    crate::account::stream::order_history(&core.hl, &core.universe, &user).await
}

macro_rules! env {
    ($state:expr, $core:ident, $settings:ident, $book:ident, $market:expr) => {
        let $core = $state.core();
        let $settings = $state.settings();
        let $book = $market.and_then(|id: &str| book_of(&$state, id));
    };
}

#[tauri::command]
pub async fn place_order(app: tauri::AppHandle, state: S<'_>, draft: crate::types::OrderDraft) -> Result<OrderResult> {
    crate::license::check_draft(&draft)?;
    env!(state, core, settings, book, Some(draft.market_id.as_str()));
    let env = Env { hl: &core.hl, uni: &core.universe, acc: &state.accounts, settings: &settings, book: book.as_ref() };
    if core.net.is_mainnet() && !draft.reduce_only {
        let n = exec::preview_only(&env, &draft).ok().and_then(|p| p.notional.or_else(|| Some(p.px.or(p.est_px)? * p.sz?)));
        order_gate(&state, n).await?;
    }
    let (r, pending) = exec::place(&env, &draft).await?;
    if let Some(plan) = pending {
        crate::trading::brackets::watch(app, plan);
    }
    Ok(r)
}

#[tauri::command]
pub async fn cancel_orders(state: S<'_>, oids: Vec<u64>) -> Result<OrderResult> {
    env!(state, core, settings, book, None::<&str>);
    let env = Env { hl: &core.hl, uni: &core.universe, acc: &state.accounts, settings: &settings, book: book.as_ref() };
    exec::cancel_checked(&env, &oids).await
}

#[tauri::command]
pub async fn cancel_all(state: S<'_>, market_id: Option<String>) -> Result<OrderResult> {
    env!(state, core, settings, book, None::<&str>);
    let env = Env { hl: &core.hl, uni: &core.universe, acc: &state.accounts, settings: &settings, book: book.as_ref() };
    exec::cancel_all(&env, market_id.as_deref()).await
}

#[tauri::command]
pub async fn modify_order(
    state: S<'_>,
    oid: u64,
    px: Option<Decimal>,
    trigger_px: Option<Decimal>,
    sz: Option<Decimal>,
) -> Result<OrderResult> {
    env!(state, core, settings, book, None::<&str>);
    if core.net.is_mainnet() {
        let grows = state
            .accounts
            .snapshot
            .read()
            .open_orders
            .iter()
            .find(|o| o.oid == oid && !o.reduce_only)
            .and_then(|o| sz.filter(|n| *n > o.sz).map(|n| n * px.or(trigger_px).unwrap_or(o.limit_px)));
        if grows.is_some() {
            order_gate(&state, grows).await?;
        }
    }
    let env = Env { hl: &core.hl, uni: &core.universe, acc: &state.accounts, settings: &settings, book: book.as_ref() };
    exec::modify(&env, oid, px, trigger_px, sz).await
}

#[tauri::command]
pub async fn set_leverage(state: S<'_>, market_id: String, leverage: u32, cross: bool) -> Result<()> {
    env!(state, core, settings, book, None::<&str>);
    let env = Env { hl: &core.hl, uni: &core.universe, acc: &state.accounts, settings: &settings, book: book.as_ref() };
    exec::set_leverage(&env, &market_id, leverage, cross).await
}

#[tauri::command]
pub async fn adjust_margin(state: S<'_>, market_id: String, usd: Decimal) -> Result<()> {
    env!(state, core, settings, book, None::<&str>);
    let env = Env { hl: &core.hl, uni: &core.universe, acc: &state.accounts, settings: &settings, book: book.as_ref() };
    exec::adjust_margin(&env, &market_id, usd).await
}

#[tauri::command]
pub async fn close_position(state: S<'_>, market_id: String, pct: Decimal, limit_px: Option<Decimal>) -> Result<OrderResult> {
    env!(state, core, settings, book, Some(market_id.as_str()));
    let env = Env { hl: &core.hl, uni: &core.universe, acc: &state.accounts, settings: &settings, book: book.as_ref() };
    exec::close_position(&env, &market_id, pct, limit_px).await
}

#[tauri::command]
pub async fn reverse_position(state: S<'_>, market_id: String) -> Result<OrderResult> {
    env!(state, core, settings, book, Some(market_id.as_str()));
    if core.net.is_mainnet() {
        let size = state.accounts.snapshot.read().positions.iter().find(|p| p.market_id == market_id).map(|p| p.size);
        let px = book.as_ref().and_then(|b| b.mid()).or_else(|| core.universe.ctx(&market_id).and_then(|c| c.mark_px));
        if let (Some(size), Some(px)) = (size, px) {
            order_gate(&state, Some(size * px)).await?;
        }
    }
    let env = Env { hl: &core.hl, uni: &core.universe, acc: &state.accounts, settings: &settings, book: book.as_ref() };
    exec::reverse_position(&env, &market_id).await
}

#[tauri::command]
pub async fn set_position_tpsl(
    state: S<'_>,
    market_id: String,
    tp: Option<Decimal>,
    sl: Option<Decimal>,
    tps: Option<Vec<crate::types::TpLevel>>,
) -> Result<OrderResult> {
    env!(state, core, settings, book, None::<&str>);
    let env = Env { hl: &core.hl, uni: &core.universe, acc: &state.accounts, settings: &settings, book: book.as_ref() };
    exec::set_position_tpsl(&env, &market_id, tp, sl, tps.as_deref()).await
}

#[tauri::command]
pub async fn twap_cancel(state: S<'_>, market_id: String, twap_id: u64) -> Result<OrderResult> {
    env!(state, core, settings, book, None::<&str>);
    let env = Env { hl: &core.hl, uni: &core.universe, acc: &state.accounts, settings: &settings, book: book.as_ref() };
    exec::twap_cancel(&env, &market_id, twap_id).await
}

#[tauri::command]
pub async fn kill_switch(state: S<'_>) -> Result<OrderResult> {
    env!(state, core, settings, book, None::<&str>);
    if let Some(algo) = crate::algo::get() {
        algo.pause_all(&state).await;
    }
    let env = Env { hl: &core.hl, uni: &core.universe, acc: &state.accounts, settings: &settings, book: book.as_ref() };
    let r = exec::kill_switch(&env).await?;
    tracing::warn!(ok = r.ok, "Kill-Switch ausgelöst");
    Ok(r)
}

pub fn start_dead_man(state: &AppState, secs: Option<u32>) {
    if let Some(t) = state.deadman.lock().take() {
        t.abort();
    }
    let core = state.core();
    let acc = state.accounts.clone();
    match secs {
        Some(secs) => {
            let secs = secs.max(10) as u64;
            let task = tokio::spawn(async move {
                loop {
                    if acc.active().map(|a| a.can_trade).unwrap_or(false) {
                        let t = now_ms() as u64 + secs * 1000;
                        if let Err(e) = exec::schedule_cancel(&core.hl, &acc, Some(t)).await {
                            tracing::warn!(error = %e, "Dead-Man-Switch: Erneuerung fehlgeschlagen");
                        }
                    }
                    tokio::time::sleep(std::time::Duration::from_secs((secs / 3).max(5))).await;
                }
            });
            *state.deadman.lock() = Some(task);
        }
        None => {
            tokio::spawn(async move {
                if acc.active().map(|a| a.can_trade).unwrap_or(false) {
                    let _ = exec::schedule_cancel(&core.hl, &acc, None).await;
                }
            });
        }
    }
}

#[tauri::command]
pub async fn set_dead_man(state: S<'_>, secs: Option<u32>) -> Result<Settings> {
    let mut s = state.settings();
    s.dead_man_secs = secs.map(|x| x.max(10));
    state.db.set("settings", &s)?;
    *state.settings.write() = s.clone();
    start_dead_man(&state, s.dead_man_secs);
    Ok(s)
}

#[tauri::command]
pub async fn compute_indicators(
    candles: Vec<crate::types::Candle>,
    specs: Vec<crate::types::IndicatorSpec>,
) -> Result<Vec<crate::types::IndicatorOut>> {
    Ok(specs.iter().map(|s| crate::market::indicators::compute(&candles, s)).collect())
}

#[tauri::command]
pub async fn list_alerts(state: S<'_>) -> Result<Vec<crate::types::Alert>> {
    Ok(state.core().alerts.list())
}

#[tauri::command]
pub async fn add_alert(state: S<'_>, market_id: String, price: Decimal, note: Option<String>) -> Result<crate::types::Alert> {
    let core = state.core();
    if core.universe.market(&market_id).is_none() {
        return Err(AppError::UnknownMarket(market_id));
    }
    let mark = core.universe.ctx(&market_id).and_then(|c| c.mark_px.or(c.mid_px));
    let a = core.alerts.add(&market_id, price, note.unwrap_or_default(), mark)?;
    state.hub.emit(AppEvent::AlertsChanged);
    Ok(a)
}

#[tauri::command]
pub async fn delete_alert(state: S<'_>, id: i64) -> Result<()> {
    state.core().alerts.delete(id)?;
    state.hub.emit(AppEvent::AlertsChanged);
    Ok(())
}

fn active_user(state: &AppState) -> Result<String> {
    Ok(state.accounts.active().ok_or(AppError::NoAccount)?.user)
}

#[tauri::command]
pub async fn get_portfolio(state: S<'_>) -> Result<Vec<crate::types::PortfolioPeriod>> {
    let user = active_user(&state)?;
    crate::account::history::portfolio(&state.core().hl, &user).await
}

#[tauri::command]
pub async fn fills_history(state: S<'_>, start: i64, end: Option<i64>) -> Result<Vec<crate::types::Fill>> {
    let user = active_user(&state)?;
    let core = state.core();
    crate::account::history::fills(&core.hl, &core.universe, &user, start, end.unwrap_or_else(now_ms)).await
}

#[tauri::command]
pub async fn user_funding_history(state: S<'_>, start: i64, end: Option<i64>) -> Result<Vec<crate::types::FundingPayment>> {
    let user = active_user(&state)?;
    crate::account::history::funding(&state.core().hl, &user, start, end.unwrap_or_else(now_ms)).await
}

#[tauri::command]
pub async fn ledger_history(state: S<'_>, start: i64, end: Option<i64>) -> Result<Vec<crate::types::LedgerEntry>> {
    let user = active_user(&state)?;
    crate::account::history::ledger(&state.core().hl, &user, start, end.unwrap_or_else(now_ms)).await
}

#[tauri::command]
pub async fn twap_history(state: S<'_>) -> Result<Vec<crate::types::Fill>> {
    let user = active_user(&state)?;
    let core = state.core();
    crate::account::history::twap_fills(&core.hl, &core.universe, &user).await
}

#[tauri::command]
pub async fn funding_rates(state: S<'_>) -> Result<Vec<crate::types::FundingRow>> {
    let core = state.core();
    crate::market::funding::rates(&core.hl, &core.universe).await
}

#[tauri::command]
pub async fn funding_history(state: S<'_>, market_id: String, start: i64) -> Result<Vec<crate::types::FundingPoint>> {
    let core = state.core();
    let m = core.universe.market(&market_id).ok_or_else(|| AppError::UnknownMarket(market_id.clone()))?;
    crate::market::funding::history(&core.hl, &m.coin, start).await
}

#[tauri::command]
pub async fn export_csv(state: S<'_>, file_name: String, rows: Vec<Vec<String>>) -> Result<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let app = state.app.clone();
    let path = tokio::task::spawn_blocking(move || {
        app.dialog().file().set_file_name(&file_name).add_filter("CSV", &["csv"]).blocking_save_file()
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?;
    let Some(path) = path else { return Ok(None) };
    let path = path.into_path().map_err(|e| AppError::Other(e.to_string()))?;
    let esc = |c: &String| {
        if c.contains([',', '"', '\n']) {
            format!("\"{}\"", c.replace('"', "\"\""))
        } else {
            c.clone()
        }
    };
    let body: String = rows.iter().map(|r| r.iter().map(esc).collect::<Vec<_>>().join(",") + "\n").collect();
    std::fs::write(&path, body).map_err(|e| AppError::Other(e.to_string()))?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
pub async fn prepare_user_action(state: S<'_>, action: crate::types::UserAction, chain_id: u64) -> Result<SignRequest> {
    let core = state.core();
    state.user_signer.prepare(&core.hl, &state.accounts, chain_id, &action)
}

#[tauri::command]
pub async fn submit_user_action(state: S<'_>, request_id: String, signature: String) -> Result<()> {
    let core = state.core();
    state.user_signer.submit(&core.hl, &request_id, &signature).await
}

#[tauri::command]
pub async fn deposit_tx(state: S<'_>, amount: Decimal) -> Result<crate::types::DepositTx> {
    let net = state.core().net;
    if net.is_mainnet() && !crate::network::mainnet_unlocked() {
        return Err(AppError::NotPermitted(tr!("Mainnet ist noch nicht freigeschaltet")));
    }
    crate::trading::user_actions::deposit_tx(net, amount)
}

#[tauri::command]
pub async fn list_vaults(state: S<'_>, extra: Vec<String>) -> Result<Vec<crate::types::VaultInfo>> {
    let user = state.accounts.active().map(|a| a.user);
    crate::trading::user_actions::vaults(&state.core().hl, user.as_deref(), &extra).await
}

#[tauri::command]
pub async fn vault_details(state: S<'_>, address: String) -> Result<crate::types::VaultInfo> {
    let user = state.accounts.active().map(|a| a.user);
    crate::trading::user_actions::vault_details(&state.core().hl, &address, user.as_deref()).await
}

#[tauri::command]
pub async fn staking_state(state: S<'_>) -> Result<crate::types::StakingState> {
    let user = state.accounts.active().map(|a| a.user);
    crate::trading::user_actions::staking(&state.core().hl, user.as_deref()).await
}

#[tauri::command]
pub async fn phantom_connect(state: S<'_>, label: String) -> Result<AccountInfo> {
    crate::auth::verify(&tr!("Agent-Schlüssel anlegen")).await?;
    let core = state.core();
    let job = crate::bridge::Job::Agent { label };
    match crate::bridge::run(job, core.hl.clone(), state.accounts.clone(), state.user_signer.clone(), &state.bridge_cancel).await? {
        crate::bridge::Outcome::Account(a) => Ok(a),
        crate::bridge::Outcome::Done(_) => Err(AppError::Other(tr!("Unerwartetes Ergebnis"))),
    }
}

#[tauri::command]
pub async fn phantom_user_action(state: S<'_>, action: crate::types::UserAction) -> Result<String> {
    let core = state.core();
    let job = crate::bridge::Job::User(action);
    match crate::bridge::run(job, core.hl.clone(), state.accounts.clone(), state.user_signer.clone(), &state.bridge_cancel).await? {
        crate::bridge::Outcome::Done(m) => Ok(m),
        crate::bridge::Outcome::Account(_) => Err(AppError::Other(tr!("Unerwartetes Ergebnis"))),
    }
}

#[tauri::command]
pub async fn phantom_cancel(state: S<'_>) -> Result<()> {
    if let Some(tx) = state.bridge_cancel.lock().take() {
        let _ = tx.send(());
    }
    Ok(())
}

#[tauri::command]
pub async fn ledger_address(index: u32) -> Result<String> {
    let _device = crate::ledger::LOCK.lock().await;
    let signer = crate::ledger::open(index, true).await?;
    Ok(alloy::primitives::Address::to_checksum(&alloy::signers::Signer::address(&signer), None))
}

#[tauri::command]
pub async fn ledger_connect(state: S<'_>, label: String, index: u32) -> Result<AccountInfo> {
    crate::auth::verify(&tr!("Ledger-Konto mit Agent-Schlüssel anlegen")).await?;
    let _device = crate::ledger::LOCK.lock().await;
    let core = state.core();
    if core.net.is_mainnet() && !crate::network::mainnet_unlocked() {
        return Err(AppError::NotPermitted(tr!("Mainnet ist noch nicht freigeschaltet")));
    }
    let signer = crate::ledger::open(index, true).await?;
    let address = format!("{:#x}", alloy::signers::Signer::address(&signer));
    let chain_id = crate::ledger::chain_id(core.net);
    let req = state.accounts.prepare_agent(core.net, &address, chain_id, &label, crate::types::WalletMode::Ledger)?;
    let sig = crate::ledger::sign_typed(&signer, &req.typed_data).await?;
    let info = state.accounts.finish_agent(&core.hl, &req.request_id, &sig).await?;
    state.db.set(&format!("ledger_index:{address}"), &index)?;
    tracing::info!(%address, index, "Ledger verbunden");
    Ok(info)
}

#[tauri::command]
pub async fn ledger_user_action(state: S<'_>, action: crate::types::UserAction) -> Result<String> {
    let _device = crate::ledger::LOCK.lock().await;
    let core = state.core();
    let active = state.accounts.active().ok_or(AppError::NoAccount)?;
    let main = active.account.address.to_lowercase();
    let index: u32 = state.db.get(&format!("ledger_index:{main}"))?.unwrap_or(0);
    let signer = crate::ledger::open(index, false).await?;
    if format!("{:#x}", alloy::signers::Signer::address(&signer)) != main {
        return Err(AppError::Signing(
            tr!("Am Ledger ist ein anderes Konto aktiv als in LTX. Richtigen Ledger anschließen oder das Konto neu verbinden."),
        ));
    }
    let req = state.user_signer.prepare(&core.hl, &state.accounts, crate::ledger::chain_id(core.net), &action)?;
    let sig = crate::ledger::sign_typed(&signer, &req.typed_data).await?;
    state.user_signer.submit(&core.hl, &req.request_id, &sig).await?;
    Ok(tr!("Auf dem Ledger bestätigt und gesendet"))
}

#[tauri::command]
pub async fn ledger_deposit(state: S<'_>, index: Option<u32>, amount: Decimal) -> Result<String> {
    let _device = crate::ledger::LOCK.lock().await;
    let core = state.core();
    if core.net.is_mainnet() && !crate::network::mainnet_unlocked() {
        return Err(AppError::NotPermitted(tr!("Mainnet ist noch nicht freigeschaltet")));
    }
    let dep = crate::trading::user_actions::deposit_tx(core.net, amount)?;
    let index = match index {
        Some(i) => i,
        None => {
            let active = state.accounts.active().ok_or(AppError::NoAccount)?;
            if active.account.mode != crate::types::WalletMode::Ledger {
                return Err(AppError::NotPermitted(tr!("Aktives Konto ist kein Ledger-Konto")));
            }
            let main = active.account.address.to_lowercase();
            state.db.get(&format!("ledger_index:{main}"))?.unwrap_or(0)
        }
    };
    let units = rust_decimal::prelude::ToPrimitive::to_u128(&(amount * rust_decimal_macros::dec!(1000000)).trunc())
        .ok_or_else(|| AppError::Invalid(tr!("Betrag ungültig")))?;
    let signer = crate::ledger::open(index, false).await?;
    let rpc = crate::arbitrum::Rpc::new(core.net, core.hl.info.http().clone());
    let hash = crate::ledger::deposit(&signer, &rpc, &dep, units).await?;
    Ok(tr!(
        "Einzahlung über Arbitrum gesendet (Tx {}…{}). Hyperliquid schreibt sie in etwa einer Minute gut.",
        &hash[..10],
        &hash[hash.len().saturating_sub(6)..]
    ))
}

#[tauri::command]
pub async fn apply_app_icon(state: S<'_>, accent: Option<String>) -> Result<()> {
    crate::dock::apply(&state.app, accent.as_deref());
    Ok(())
}

fn engine() -> Result<Arc<crate::trading::guard::RiskEngine>> {
    crate::trading::guard::engine().ok_or_else(|| AppError::Other(tr!("Risiko-Engine nicht bereit")))
}

fn journal() -> Result<Arc<crate::journal::Journal>> {
    crate::journal::get().ok_or_else(|| AppError::Other(tr!("Journal nicht bereit")))
}

fn range_bounds(range: &str, day_start_hour: u8) -> (i64, i64) {
    let now = crate::market::universe::now_ms();
    const DAY: i64 = 86_400_000;
    let from = match range {
        "heute" => crate::trading::rules::day_bounds(now, day_start_hour).0,
        "7t" => now - 7 * DAY,
        "30t" => now - 30 * DAY,
        _ => 0,
    };
    (from, now)
}

#[tauri::command]
pub async fn risk_rules() -> Result<crate::types::RulesState> {
    Ok(engine()?.state())
}

#[tauri::command]
pub async fn risk_set_rules(rules: crate::types::RiskRules) -> Result<crate::types::RulesState> {
    crate::auth::verify(&tr!("Risiko-Regeln ändern")).await?;
    engine()?.set_rules(rules)
}

#[tauri::command]
pub async fn risk_status(state: S<'_>) -> Result<crate::types::RiskStatus> {
    let core = state.core();
    let user = state.accounts.active().map(|a| a.user);
    let snap = state.accounts.snapshot.read().clone();
    Ok(engine()?.status(core.net, user.as_deref(), &snap))
}

#[tauri::command]
pub async fn risk_set_checklist(state: S<'_>, checked: Vec<bool>) -> Result<crate::types::RiskStatus> {
    engine()?.set_checklist(checked);
    risk_status(state).await
}

#[tauri::command]
pub async fn risk_size(
    state: S<'_>,
    market_id: String,
    is_buy: bool,
    entry: Option<Decimal>,
    stop: Decimal,
    target: Option<Decimal>,
    risk: Option<Decimal>,
) -> Result<crate::types::SizeCalc> {
    use crate::trading::rules;
    let core = state.core();
    let m = core.universe.market(&market_id).ok_or_else(|| AppError::UnknownMarket(market_id.clone()))?;
    let r = engine()?.rules();
    let risk = risk.unwrap_or(r.risk_usd);
    let mut out = crate::types::SizeCalc { risk_usd: risk, ..Default::default() };
    let Some(entry) = entry.or_else(|| core.universe.ctx(&m.id).and_then(|c| c.mark_px.or(c.mid_px))) else {
        out.errors.push(tr!("Kein Einstiegspreis"));
        return Ok(out);
    };
    out.entry = Some(entry);
    if !rules::stop_side_ok(is_buy, entry, stop) {
        out.errors.push(if is_buy { tr!("Stop muss unter dem Einstieg liegen") } else { tr!("Stop muss über dem Einstieg liegen") });
        return Ok(out);
    }
    let dist = (entry - stop).abs();
    out.distance_pct = Some((dist / entry * Decimal::ONE_HUNDRED).round_dp(2));
    if let Some(t) = target {
        let good = if is_buy { t > entry } else { t < entry };
        if good {
            out.rr = Some(((t - entry).abs() / dist).round_dp(2));
        } else {
            out.errors.push(tr!("Ziel liegt auf der falschen Seite"));
        }
    }
    match rules::size_for_risk(&m, risk, entry, stop) {
        Some(sz) => {
            let notional = (sz * entry).round_dp(2);
            out.size = Some(sz);
            out.notional = Some(notional);
            let snap = state.accounts.snapshot.read().clone();
            let lev = snap.asset.as_ref().filter(|a| a.coin == m.coin).map(|a| a.leverage).unwrap_or(1).max(1);
            out.margin = Some((notional / Decimal::from(lev)).round_dp(2));
            if r.max_lev && lev > r.max_leverage {
                out.errors.push(tr!("Hebel {}x über der Regel von {}x", lev, r.max_leverage));
            }
        }
        None => out.errors.push(tr!("Risiko zu klein für die kleinste Größe dieses Markts")),
    }
    Ok(out)
}

#[tauri::command]
pub async fn journal_trades(state: S<'_>, range: String) -> Result<Vec<crate::types::JournalTrade>> {
    let Some(a) = state.accounts.active() else { return Ok(vec![]) };
    let (from, to) = range_bounds(&range, engine()?.rules().day_start_hour);
    Ok(crate::journal::Journal::trades(&state.db, state.core().net, &a.user, from, to))
}

#[tauri::command]
pub async fn journal_stats(state: S<'_>, range: String) -> Result<crate::types::JournalStats> {
    let (from, to) = range_bounds(&range, engine()?.rules().day_start_hour);
    let trades = match state.accounts.active() {
        Some(a) => crate::journal::Journal::trades(&state.db, state.core().net, &a.user, from, to),
        None => vec![],
    };
    Ok(crate::journal::stats::compute(&trades, &range, from, to))
}

#[tauri::command]
pub async fn journal_update(id: i64, setup: Option<String>, note: String) -> Result<()> {
    journal()?.update(id, setup, note)
}

#[tauri::command]
pub async fn journal_snapshot(id: i64, exit: bool) -> Result<Option<crate::types::TradeSnapshot>> {
    Ok(journal()?.snapshot(id, exit))
}

#[tauri::command]
pub async fn journal_setups() -> Result<Vec<String>> {
    Ok(journal()?.setups())
}

#[tauri::command]
pub async fn journal_setup_add(name: String) -> Result<()> {
    journal()?.add_setup(&name)
}

#[tauri::command]
pub async fn journal_setup_rename(old: String, new: Option<String>) -> Result<()> {
    journal()?.rename_setup(&old, new.as_deref().filter(|n| !n.trim().is_empty()))
}

fn export_dir(state: &AppState) -> Result<std::path::PathBuf> {
    use tauri::Manager;
    let dir = state.app.path().download_dir().map_err(|e| AppError::Other(e.to_string()))?.join("LTX");
    std::fs::create_dir_all(&dir).map_err(|e| AppError::Other(e.to_string()))?;
    Ok(dir)
}

#[tauri::command]
pub async fn journal_export(state: S<'_>, range: String, format: String) -> Result<String> {
    let a = state.accounts.active().ok_or(AppError::NoAccount)?;
    let (from, to) = range_bounds(&range, engine()?.rules().day_start_hour);
    let trades = crate::journal::Journal::trades(&state.db, state.core().net, &a.user, from, to);
    let closed = crate::journal::stats::closed_in(&trades, from, to);
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H%M");
    let (name, body) = if format == "md" {
        let s = crate::journal::stats::compute(&trades, &range, from, to);
        (format!("LTX-Journal-{range}-{stamp}.md"), crate::journal::stats::to_markdown("LTX Journal", &s, &closed))
    } else {
        (format!("LTX-Journal-{range}-{stamp}.csv"), crate::journal::stats::to_csv(&closed))
    };
    let path = export_dir(&state)?.join(name);
    std::fs::write(&path, body).map_err(|e| AppError::Other(e.to_string()))?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub async fn journal_report(state: S<'_>) -> Result<String> {
    let a = state.accounts.active().ok_or(AppError::NoAccount)?;
    let g = engine()?;
    let r = g.rules();
    let now = crate::market::universe::now_ms();
    let (from, _, day) = crate::trading::rules::day_bounds(now, r.day_start_hour);
    let net = state.core().net;
    let (md, _) = session_report_md(&state.db, net, &a.user, &day, from, now, &g);
    journal()?.save_report(net, &a.user, &day, &md)?;
    let path = export_dir(&state)?.join(tr!("LTX-Sitzungsbericht-{}.md", day));
    std::fs::write(&path, md).map_err(|e| AppError::Other(e.to_string()))?;
    Ok(path.display().to_string())
}

fn session_report_md(
    db: &crate::db::Db,
    net: Network,
    user: &str,
    day: &str,
    from: i64,
    to: i64,
    g: &crate::trading::guard::RiskEngine,
) -> (String, u32) {
    let trades = crate::journal::Journal::trades(db, net, user, from, to);
    let closed = crate::journal::stats::closed_in(&trades, from, to);
    let s = crate::journal::stats::compute(&trades, "heute", from, to);
    let mut notes = Vec::new();
    if let Some(l) = g.lock(net, user) {
        notes.push(tr!("Sperre: {}", l.reason));
    }
    let open = trades.iter().filter(|t| t.open).count();
    if open > 0 {
        notes.push(tr!("{} Trade(s) noch offen", open));
    }
    (crate::journal::stats::session_report(day, &s, &closed, &notes), s.count)
}

pub fn spawn_session_reports(accounts: Arc<crate::account::AccountManager>, db: Arc<crate::db::Db>, hub: Arc<crate::hub::Hub>) {
    tauri::async_runtime::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(60));
        loop {
            tick.tick().await;
            let (Some(a), Some(g), Some(j)) = (accounts.active(), crate::trading::guard::engine(), crate::journal::get()) else { continue };
            let net = a.account.network;
            let now = crate::market::universe::now_ms();
            let (start, end, key) = crate::trading::rules::day_bounds(now, g.rules().day_start_hour);
            let k = format!("report_day:{}:{}", net.as_str(), a.user.to_lowercase());
            let last: Option<(String, i64, i64)> = db.get(&k).ok().flatten();
            match last {
                Some((day, from, to)) if day != key => {
                    let (md, count) = session_report_md(&db, net, &a.user, &day, from, to, &g);
                    if count > 0 {
                        let _ = j.save_report(net, &a.user, &day, &md);
                        hub.emit(crate::types::AppEvent::Notice(crate::types::Notice {
                            level: crate::types::NoticeLevel::Info,
                            title: tr!("Sitzungsbericht"),
                            body: tr!("Bericht für {} gespeichert (Risiko & Journal).", day),
                        }));
                    }
                    let _ = db.set(&k, &(key, start, end));
                }
                None => {
                    let _ = db.set(&k, &(key, start, end));
                }
                _ => {}
            }
        }
    });
}

#[tauri::command]
pub fn update_status() -> crate::types::UpdateStatus {
    crate::updater::status()
}

#[tauri::command]
pub async fn check_update(app: tauri::AppHandle) -> Result<crate::types::UpdateStatus> {
    crate::updater::run(&app).await;
    Ok(crate::updater::status())
}

#[tauri::command]
pub fn restart_app(app: tauri::AppHandle) {
    app.restart();
}

#[tauri::command]
pub async fn set_language(lang: String) -> Result<()> {
    crate::i18n::set_english(lang != "de");
    Ok(())
}

fn pro_engine() -> Result<Arc<crate::pro::ProEngine>> {
    crate::pro::get().ok_or_else(|| AppError::Other(tr!("Pro-Modul nicht bereit")))
}

#[tauri::command]
pub async fn pro_state() -> Result<crate::types::ProState> {
    Ok(pro_engine()?.state())
}

#[tauri::command]
pub async fn pro_materialize(state: S<'_>, plan_id: Option<i64>) -> Result<String> {
    let e = pro_engine()?;
    match plan_id {
        Some(id) => {
            let core = state.core();
            let settings = state.settings();
            let market = e.open_plans().into_iter().find(|p| p.id == id).map(|p| p.market_id).unwrap_or_default();
            let book = book_of(&state, &market);
            let env = Env { hl: &core.hl, uni: &core.universe, acc: &state.accounts, settings: &settings, book: book.as_ref() };
            e.materialize(&env, id, "Knopf").await?;
            Ok(tr!("Stop an der Börse"))
        }
        None => {
            let (ok, errors) = e.materialize_all(&state, "Knopf").await;
            if errors.is_empty() {
                Ok(tr!("{} Stop(s) an die Börse gelegt", ok))
            } else {
                Err(AppError::Invalid(errors.join(" · ")))
            }
        }
    }
}

#[tauri::command]
pub async fn pro_templates(state: S<'_>) -> Result<Vec<crate::types::AutoTemplate>> {
    Ok(crate::pro::store::templates(&state.db))
}

#[tauri::command]
pub async fn pro_template_save(state: S<'_>, name: String, auto: crate::types::Automation) -> Result<Vec<crate::types::AutoTemplate>> {
    if name.trim().is_empty() {
        return Err(AppError::Invalid(tr!("Name fehlt")));
    }
    crate::pro::store::save_template(&state.db, &name, &auto)?;
    Ok(crate::pro::store::templates(&state.db))
}

#[tauri::command]
pub async fn pro_template_delete(state: S<'_>, id: i64) -> Result<Vec<crate::types::AutoTemplate>> {
    crate::pro::store::delete_template(&state.db, id)?;
    Ok(crate::pro::store::templates(&state.db))
}

#[tauri::command]
pub async fn pro_set_auto(plan_id: i64, auto: Option<crate::types::Automation>) -> Result<()> {
    let e = pro_engine()?;
    e.update_plan(plan_id, |x| {
        x.auto = auto;
        crate::pro::push_log(x, "auto", crate::i18n::text(if x.auto.is_some() { "Automationen geändert" } else { "Automationen aus" }));
    })
    .ok_or_else(|| AppError::Invalid(tr!("Plan nicht gefunden")))?;
    e.emit();
    Ok(())
}

fn screener() -> Result<Arc<crate::screener::Screener>> {
    crate::screener::get().ok_or_else(|| AppError::Invalid(tr!("Screener nicht bereit")))
}

#[tauri::command]
pub async fn screener_filters() -> Result<Vec<crate::types::ScreenerFilter>> {
    Ok(screener()?.filters())
}

#[tauri::command]
pub async fn screener_save_filter(filter: crate::types::ScreenerFilter) -> Result<Vec<crate::types::ScreenerFilter>> {
    let sc = screener()?;
    if filter.builtin || filter.id < 0 {
        return Err(AppError::Invalid(tr!("Fertige Filter lassen sich nicht ändern")));
    }
    if filter.name.trim().is_empty() || filter.conds.is_empty() {
        return Err(AppError::Invalid(tr!("Name und mindestens eine Bedingung nötig")));
    }
    crate::screener::filters::save(sc.db(), &filter)?;
    Ok(sc.reload_filters())
}

#[tauri::command]
pub async fn screener_delete_filter(id: i64) -> Result<Vec<crate::types::ScreenerFilter>> {
    let sc = screener()?;
    if id < 0 {
        return Err(AppError::Invalid(tr!("Fertige Filter lassen sich nicht löschen")));
    }
    crate::screener::filters::delete(sc.db(), id)?;
    Ok(sc.reload_filters())
}

#[tauri::command]
pub async fn screener_set_alarm(id: i64, on: bool) -> Result<Vec<crate::types::ScreenerFilter>> {
    let sc = screener()?;
    crate::screener::filters::set_alarm(sc.db(), id, on)?;
    Ok(sc.reload_filters())
}

#[tauri::command]
pub async fn screener_open(on_batch: Channel<crate::types::ScreenerBatch>) -> Result<()> {
    screener()?.open(on_batch);
    Ok(())
}

#[tauri::command]
pub async fn screener_close() -> Result<()> {
    screener()?.close();
    Ok(())
}

fn algos() -> Result<Arc<crate::algo::AlgoEngine>> {
    crate::algo::get().ok_or_else(|| AppError::Invalid(tr!("Algo-Engine nicht bereit")))
}

#[tauri::command]
pub async fn algo_state(state: State<'_, AppState>) -> Result<crate::types::AlgoState> {
    let e = algos()?;
    e.ensure_scope();
    Ok(e.state(&state))
}

#[tauri::command]
pub async fn algo_submit(state: State<'_, AppState>, params: crate::types::AlgoParams) -> Result<crate::types::AlgoOrder> {
    if state.core().net.is_mainnet() && !params.reduce_only {
        let mark = state.core().universe.ctx(&params.market_id).and_then(|c| c.mark_px.or(c.mid_px));
        order_gate(&state, params.limit_px.or(mark).map(|p| p * params.total)).await?;
    }
    algos()?.submit(&state, params).await
}

#[tauri::command]
pub async fn algo_pause(state: State<'_, AppState>, id: i64) -> Result<()> {
    algos()?.pause(&state, id).await
}

#[tauri::command]
pub async fn algo_resume(state: State<'_, AppState>, id: i64) -> Result<()> {
    algos()?.resume(&state, id).await
}

#[tauri::command]
pub async fn algo_cancel(state: State<'_, AppState>, id: i64) -> Result<()> {
    algos()?.cancel(&state, id).await
}

#[tauri::command]
pub async fn pair_quote(state: State<'_, AppState>, a: String, b: String, notional: String, ratio: crate::types::PairRatio) -> Result<crate::types::PairQuote> {
    let n = notional.parse().map_err(|_| AppError::Invalid(tr!("Größe ungültig")))?;
    algos()?.pair_quote(&state, &a, &b, n, ratio).await
}

#[tauri::command]
pub async fn pair_ratio(state: State<'_, AppState>, a: String, b: String, interval: String, start: i64) -> Result<Vec<crate::types::Candle>> {
    algos()?.pair_ratio(&state, &a, &b, &interval, start).await
}

#[tauri::command]
pub async fn pair_open(state: State<'_, AppState>, draft: crate::types::PairDraft) -> Result<crate::types::Pair> {
    if state.core().net.is_mainnet() {
        order_gate(&state, Some(draft.notional)).await?;
    }
    algos()?.open_pair(&state, draft).await
}

#[tauri::command]
pub async fn pair_close(state: State<'_, AppState>, id: i64) -> Result<()> {
    algos()?.close_pair(&state, id).await
}

#[tauri::command]
pub async fn carry_markets(state: State<'_, AppState>) -> Result<Vec<crate::types::CarryMarket>> {
    Ok(algos()?.carry_markets(&state))
}

#[tauri::command]
pub async fn carry_quote(state: State<'_, AppState>, perp_id: String, notional: String) -> Result<crate::types::CarryQuote> {
    let n = notional.parse().map_err(|_| AppError::Invalid(tr!("Größe ungültig")))?;
    algos()?.carry_quote(&state, &perp_id, n).await
}

fn sessions() -> Result<Arc<crate::sessions::Sessions>> {
    crate::sessions::get().ok_or_else(|| AppError::Invalid(tr!("Handelszeiten nicht bereit")))
}

#[tauri::command]
pub async fn sessions_get() -> Result<crate::types::SessionsFile> {
    Ok(sessions()?.reload())
}

#[tauri::command]
pub async fn sessions_save(file: crate::types::SessionsFile) -> Result<crate::types::SessionsFile> {
    sessions()?.save(file)
}

#[tauri::command]
pub async fn market_hours(state: S<'_>) -> Result<Vec<crate::types::MarketHours>> {
    let s = sessions()?;
    let core = state.core();
    let now = crate::market::universe::now_ms();
    Ok(s
        .mapped()
        .iter()
        .filter_map(|id| {
            let mut h = s.hours(id, now)?;
            h.mark_oracle_pct = core.universe.ctx(id).and_then(|c| match (c.mark_px, c.oracle_px) {
                (Some(m), Some(o)) if !o.is_zero() => Some(((m - o) / o * rust_decimal::Decimal::ONE_HUNDRED).round_dp(3)),
                _ => None,
            });
            Some(h)
        })
        .collect())
}

#[tauri::command]
pub async fn calendar_list(state: S<'_>) -> Result<Vec<crate::types::CalendarEvent>> {
    Ok(crate::calendar::list(&state.db))
}

#[tauri::command]
pub async fn calendar_add(state: S<'_>, event: crate::types::CalendarEvent) -> Result<Vec<crate::types::CalendarEvent>> {
    if !crate::calendar::add(&state.db, &event)? {
        return Err(AppError::Invalid(tr!("Diesen Termin gibt es schon")));
    }
    Ok(crate::calendar::list(&state.db))
}

#[tauri::command]
pub async fn calendar_delete(state: S<'_>, id: i64) -> Result<Vec<crate::types::CalendarEvent>> {
    crate::calendar::delete(&state.db, id)?;
    Ok(crate::calendar::list(&state.db))
}

#[tauri::command]
pub async fn calendar_import(state: S<'_>) -> Result<Option<crate::types::ImportResult>> {
    use tauri_plugin_dialog::DialogExt;
    let app = state.app.clone();
    let path = tokio::task::spawn_blocking(move || {
        app.dialog().file().add_filter(crate::i18n::text("Kalender"), &["ics", "csv"]).blocking_pick_file()
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?;
    let Some(path) = path else { return Ok(None) };
    let path = path.into_path().map_err(|e| AppError::Other(e.to_string()))?;
    let text = std::fs::read_to_string(&path).map_err(|e| AppError::Other(tr!("Datei nicht lesbar: {}", e)))?;
    let core = state.core();
    let known: Vec<crate::calendar::Known> = core
        .universe
        .state
        .read()
        .stored
        .values()
        .filter(|s| !s.delisted)
        .map(|s| crate::calendar::Known { id: s.market.id.clone(), coin: s.market.coin.clone(), display: s.market.display.clone() })
        .collect();
    let ics = path.extension().map(|e| e.eq_ignore_ascii_case("ics")).unwrap_or(false) || text.trim_start().starts_with("BEGIN:VCALENDAR");
    Ok(Some(if ics { crate::calendar::import_ics(&state.db, &text, &known) } else { crate::calendar::import_csv(&state.db, &text, &known) }))
}

#[tauri::command]
pub async fn outcomes(state: S<'_>) -> Result<crate::types::OutcomeBook> {
    crate::outcome::book(&state).await
}

#[tauri::command]
pub async fn exec_report(state: S<'_>, month: Option<String>) -> Result<crate::types::ExecReport> {
    let user = active_user(&state)?;
    let core = state.core();
    let month = month.unwrap_or_else(crate::report::monthly::current_month);
    crate::report::monthly::build(&core.hl, &core.universe, core.net, &user, &month).await
}

#[tauri::command]
pub async fn portfolio_risk(state: S<'_>) -> Result<crate::types::PortfolioRisk> {
    let user = active_user(&state)?;
    let core = state.core();
    let snap = state.accounts.snapshot.read().clone();
    let risks = crate::trading::guard::engine().map(|g| g.risk_map(core.net, &user, &snap)).unwrap_or_default();
    Ok(crate::report::corr::portfolio(&core.hl, &core.universe, &snap, |p| risks.get(&p.market_id).copied().flatten()).await)
}

#[tauri::command]
pub async fn tax_export(state: S<'_>, start: i64, end: i64) -> Result<crate::types::TaxExport> {
    use tauri::Manager;
    let user = active_user(&state)?;
    let core = state.core();
    let dir = state.app.path().download_dir().map_err(|e| AppError::Other(e.to_string()))?.join("LTX");
    crate::report::tax::export(&core.hl, &core.universe, core.net, &user, start, end, &dir).await
}

#[tauri::command]
pub async fn telegram_status() -> Result<crate::types::TelegramStatus> {
    Ok(crate::remote::init().status())
}

#[tauri::command]
pub async fn telegram_set_token() -> Result<crate::types::TelegramStatus> {
    crate::auth::verify(&tr!("Telegram-Token hinterlegen")).await?;
    crate::remote::init().set_token_from_clipboard().await
}

#[tauri::command]
pub async fn telegram_delete_token() -> Result<crate::types::TelegramStatus> {
    crate::auth::verify(&tr!("Telegram-Token löschen")).await?;
    crate::remote::init().delete_token()
}

#[tauri::command]
pub async fn telegram_test() -> Result<()> {
    crate::remote::init().test()
}

async fn order_gate(state: &AppState, notional: Option<Decimal>) -> Result<()> {
    let limit = state.settings().security.touch_id_above_usd;
    match notional {
        Some(n) if n > limit => {
            let why = tr!("Mainnet-Order über {} USD senden", n.round_dp(0));
            crate::auth::verify(&why).await
        }
        _ => Ok(()),
    }
}

#[tauri::command]
pub async fn app_lock_state() -> Result<bool> {
    Ok(crate::applock::locked())
}

#[tauri::command]
pub async fn app_unlock(app: tauri::AppHandle) -> Result<bool> {
    crate::applock::unlock(&app).await?;
    Ok(crate::applock::locked())
}

#[tauri::command]
pub async fn app_lock_now(app: tauri::AppHandle) -> Result<bool> {
    crate::applock::lock_now(&app);
    Ok(true)
}

#[tauri::command]
pub async fn app_activity() -> Result<()> {
    crate::applock::touch();
    Ok(())
}

fn plugins() -> Result<std::sync::Arc<crate::plugins::Plugins>> {
    crate::plugins::get().ok_or_else(|| AppError::Other(tr!("Plugins nicht bereit")))
}

fn plugin_view(mut s: crate::types::PluginState) -> crate::types::PluginState {
    if !crate::license::active() {
        for p in &mut s.plugins {
            p.url = None;
        }
    }
    s
}

#[tauri::command]
pub async fn plugin_state() -> Result<crate::types::PluginState> {
    Ok(plugin_view(plugins()?.state()))
}

#[tauri::command]
pub async fn plugin_set_enabled(id: String, on: bool, approve: bool) -> Result<crate::types::PluginState> {
    if on {
        crate::license::require()?;
    }
    plugins()?.set_enabled(&id, on, approve).map(plugin_view)
}

#[tauri::command]
pub async fn plugin_remove(id: String) -> Result<crate::types::PluginState> {
    plugins()?.remove(&id).map(plugin_view)
}

#[tauri::command]
pub async fn plugin_inspect(state: S<'_>) -> Result<Option<crate::types::PluginInspect>> {
    use tauri_plugin_dialog::DialogExt;
    let app = state.app.clone();
    let path = tokio::task::spawn_blocking(move || app.dialog().file().set_title(crate::i18n::text("Plugin-Ordner wählen")).blocking_pick_folder())
        .await
        .map_err(|e| AppError::Other(e.to_string()))?;
    let Some(path) = path else { return Ok(None) };
    let path = path.into_path().map_err(|e| AppError::Other(e.to_string()))?;
    let p = plugins()?;
    tokio::task::spawn_blocking(move || p.inspect(path)).await.map_err(|e| AppError::Other(e.to_string()))?.map(Some)
}

#[tauri::command]
pub async fn plugin_install(token: String, confirmed: bool) -> Result<crate::types::PluginState> {
    let p = plugins()?;
    tokio::task::spawn_blocking(move || p.install(&token, confirmed)).await.map_err(|e| AppError::Other(e.to_string()))?
}

#[tauri::command]
pub async fn license_status() -> Result<crate::types::LicenseStatus> {
    Ok(crate::license::status())
}

#[tauri::command]
pub async fn license_install(app: tauri::AppHandle) -> Result<crate::types::LicenseStatus> {
    let s = tauri::async_runtime::spawn_blocking(crate::license::install_from_clipboard).await.map_err(|e| AppError::Other(e.to_string()))??;
    crate::license::changed(&app);
    Ok(s)
}

#[tauri::command]
pub async fn license_remove(app: tauri::AppHandle) -> Result<crate::types::LicenseStatus> {
    let s = tauri::async_runtime::spawn_blocking(crate::license::remove).await.map_err(|e| AppError::Other(e.to_string()))??;
    crate::license::changed(&app);
    Ok(s)
}
