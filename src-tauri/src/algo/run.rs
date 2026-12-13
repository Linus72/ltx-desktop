use super::{kind_label, log, slice_draft, AlgoEngine};
use crate::core::Core;
use crate::tr;
use crate::market::rounding::round_sz;
use crate::market::universe::now_ms;
use crate::error::AppError;
use crate::state::AppState;
use crate::trading::exec::{self, Env};
use crate::trading::preview::{slippage_px, MIN_NOTIONAL};
use crate::types::{AlgoKind, AlgoOrder, AlgoStatus, Market, NoticeLevel, OrderResult, OrderStatusView, Tif};
use rust_decimal::prelude::*;
use rust_decimal_macros::dec;
use serde_json::json;
use std::hash::BuildHasher;

const WAIT_MS: i64 = 2_000;
const CLIP_GRACE_MS: i64 = 5_000;
const PROTECT_SETTLE_MS: i64 = 3_000;
const MAX_ERRORS: u32 = 3;
const CHECK_DELAY_MS: i64 = 6_000;
const CHECK_WINDOW_MS: i64 = 20_000;

pub fn jitter(pct: Decimal) -> Decimal {
    if pct <= Decimal::ZERO {
        return Decimal::ONE;
    }
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or_default();
    let r = std::collections::hash_map::RandomState::new().hash_one(seed) % 2_000_001;
    let u = Decimal::from(r) / Decimal::from(1_000_000) - Decimal::ONE;
    Decimal::ONE + u * pct / Decimal::ONE_HUNDRED
}

pub(crate) fn min_size(m: &Market, px: Decimal) -> Decimal {
    if px <= Decimal::ZERO {
        return Decimal::ZERO;
    }
    (MIN_NOTIONAL * dec!(1.05) / px).round_dp_with_strategy(m.sz_decimals, RoundingStrategy::AwayFromZero)
}

fn leaves_dust(m: &Market, rest: Decimal, sz: Decimal, min: Decimal) -> bool {
    let left = round_sz(m, rest - sz);
    left.is_zero() || left < min
}

pub(crate) fn twap_slice(m: &Market, rest: Decimal, left: u32, factor: Decimal, min: Decimal) -> Decimal {
    let sz = round_sz(m, rest / Decimal::from(left.max(1)) * factor).max(min);
    if left <= 1 || sz.is_zero() || sz >= rest || leaves_dust(m, rest, sz, min) {
        rest
    } else {
        sz
    }
}

pub(crate) fn iceberg_clip(m: &Market, rest: Decimal, visible: Decimal, factor: Decimal, min: Decimal) -> Decimal {
    let sz = round_sz(m, visible * factor).max(min).min(rest);
    if sz.is_zero() || leaves_dust(m, rest, sz, min) {
        rest
    } else {
        sz
    }
}

pub fn add_fill(a: &mut AlgoOrder, sz: Decimal, px: Decimal) {
    if sz <= Decimal::ZERO {
        return;
    }
    let cost = a.avg_px.unwrap_or_default() * a.filled + px * sz;
    a.filled += sz;
    a.avg_px = Some((cost / a.filled).round_dp(8));
    a.last_fill_at = now_ms();
}

fn unclear(e: &AppError) -> bool {
    matches!(e, AppError::Http(_) | AppError::Ws(_) | AppError::Decode(_))
}

fn alo_reject(e: &str) -> bool {
    let m = e.to_lowercase();
    m.contains("post only") || m.contains("post-only") || m.contains("badalopx")
}

pub fn outcome(r: &OrderResult) -> (Decimal, Option<Decimal>, Option<String>, Option<u64>) {
    let mut sz = Decimal::ZERO;
    let mut cost = Decimal::ZERO;
    let mut err = None;
    let mut resting = None;
    for s in &r.statuses {
        match s {
            OrderStatusView::Filled { total_sz, avg_px, .. } => {
                sz += *total_sz;
                cost += *total_sz * *avg_px;
            }
            OrderStatusView::Resting { oid } => resting = Some(*oid),
            OrderStatusView::Error { message } => err = Some(message.clone()),
            OrderStatusView::Waiting { .. } => {}
        }
    }
    if err.is_none() && !r.ok && !r.message.is_empty() {
        err = Some(r.message.clone());
    }
    let avg = (!sz.is_zero()).then(|| (cost / sz).round_dp(8));
    (sz, avg, err, resting)
}

pub async fn bbo(st: &AppState, core: &Core, m: &Market) -> Option<(Decimal, Decimal)> {
    if let Some(b) = crate::pro::protect::book(st, &m.id) {
        if let (Some(bid), Some(ask)) = (b.best_bid(), b.best_ask()) {
            return Some((bid, ask));
        }
    }
    let v = core.hl.info.post(json!({ "type": "l2Book", "coin": m.coin }), 0).await.ok()?;
    let lv = v.get("levels")?.as_array()?;
    let best = |i: usize| lv.get(i)?.as_array()?.first()?.get("px").and_then(crate::hl::wire::dec);
    Some((best(0)?, best(1)?))
}

impl AlgoEngine {
    fn wait(&self, id: i64, why: &str, until: i64) {
        self.update_algo(id, |x| {
            if !matches!(x.status, AlgoStatus::Running | AlgoStatus::Waiting) {
                return;
            }
            if x.reason.as_deref() != Some(why) {
                log(x, tr!("Wartet: {}", why));
            }
            x.status = AlgoStatus::Waiting;
            x.reason = Some(why.into());
            x.next_at = until;
        });
    }

    fn halt(&self, id: i64, status: AlgoStatus, why: &str) {
        let changed = self
            .update_algo(id, |x| {
                if !matches!(x.status, AlgoStatus::Running | AlgoStatus::Waiting) {
                    return false;
                }
                x.status = status;
                x.reason = Some(why.into());
                log(x, why.to_string());
                true
            })
            .unwrap_or(false);
        if changed {
            if let Some(a) = self.algo(id) {
                self.alarm(&tr!("{} angehalten", kind_label(a.params.kind)), &format!("{}: {why}", a.display));
            }
        }
    }

    fn finish_dust(&self, id: i64, rest: Decimal) {
        self.update_algo(id, |x| log(x, tr!("Rest {} unter dem Mindestwert von {} USD, Auftrag beendet", rest.normalize(), MIN_NOTIONAL)));
        self.finish(id);
    }

    fn finish(&self, id: i64) {
        let done = self
            .update_algo(id, |x| {
                if !matches!(x.status, AlgoStatus::Running | AlgoStatus::Waiting) {
                    return None;
                }
                x.status = AlgoStatus::Done;
                x.reason = None;
                let text = tr!("Fertig: {} @ {}", x.filled, x.avg_px.map(|p| p.normalize().to_string()).unwrap_or_else(|| "–".into()));
                log(x, text.clone());
                Some((kind_label(x.params.kind), x.display.clone(), text))
            })
            .flatten();
        if let Some((kind, display, text)) = done {
            self.notify(NoticeLevel::Success, &tr!("{} fertig", kind), &format!("{display}: {text}"));
        }
    }

    fn after_send(&self, id: i64, r: &OrderResult, sz: Decimal, next: i64) -> Option<u64> {
        let (fsz, fpx, err, resting) = outcome(r);
        self.update_algo(id, |x| {
            x.slices_sent += 1;
            x.next_at = next;
            let n = x.slices_sent;
            if fsz > Decimal::ZERO {
                add_fill(x, fsz, fpx.unwrap_or_default());
                x.errors = 0;
                log(x, tr!("Slice {}: {} von {} @ {}", n, fsz, sz, fpx.unwrap_or_default().normalize()));
            } else if let Some(e) = &err {
                x.errors += 1;
                log(x, tr!("Slice {}: Fehler ({})", n, e));
            } else if resting.is_none() {
                log(x, tr!("Slice {}: nicht gefüllt", n));
            }
            if x.status == AlgoStatus::Waiting {
                x.status = AlgoStatus::Running;
                x.reason = None;
            }
        });
        if self.algo(id).map(|a| a.errors >= MAX_ERRORS).unwrap_or(false) {
            self.halt(id, AlgoStatus::Paused, &tr!("Drei Fehler in Folge"));
        }
        resting
    }

    pub(crate) async fn step_twap(&self, st: &AppState, a: AlgoOrder) {
        let now = now_ms();
        if now < a.next_at {
            return;
        }
        let core = st.core();
        let settings = st.settings();
        let Some(m) = core.universe.market(&a.params.market_id) else {
            self.halt(a.id, AlgoStatus::Failed, &tr!("Markt nicht mehr verfügbar"));
            return;
        };
        let rest = round_sz(&m, a.params.total - a.filled);
        if rest.is_zero() {
            self.finish(a.id);
            return;
        }
        let Some((bid, ask)) = bbo(st, &core, &m).await else {
            self.wait(a.id, &tr!("Kein Orderbuch"), now + WAIT_MS);
            return;
        };
        let buy = a.params.side.is_buy();
        let mid = (bid + ask) / Decimal::TWO;
        if let Some(max) = a.params.max_spread_bps {
            let bps = if mid.is_zero() { Decimal::ZERO } else { (ask - bid) / mid * dec!(10000) };
            if bps > max {
                self.wait(a.id, &tr!("Spread {} bps über {} bps", bps.round_dp(1), max.normalize()), now + WAIT_MS);
                return;
            }
        }
        let opp = if buy { ask } else { bid };
        if let Some(lim) = a.params.limit_px {
            if (buy && opp > lim) || (!buy && opp < lim) {
                self.wait(a.id, &tr!("Preis jenseits der Grenze {}", lim.normalize()), now + WAIT_MS);
                return;
            }
        }
        let slip = a.params.slippage_pct.unwrap_or(settings.slippage_pct);
        let mut px = slippage_px(&m, opp, buy, slip);
        if let Some(lim) = a.params.limit_px {
            px = if buy { px.min(lim) } else { px.max(lim) };
        }
        let min = min_size(&m, px);
        if rest < min {
            self.finish_dust(a.id, rest);
            return;
        }
        let left = a.params.slices.saturating_sub(a.slices_sent).max(1);
        let sz = twap_slice(&m, rest, left, jitter(a.params.jitter_pct), min);
        let interval = (a.params.minutes as i64 * 60_000 / a.params.slices.max(1) as i64).max(super::MIN_SLICE_GAP_MS);
        let next = now + (Decimal::from(interval) * jitter(a.params.jitter_pct)).to_i64().unwrap_or(interval);
        let book = crate::pro::protect::book(st, &m.id);
        let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: book.as_ref() };
        let d = slice_draft(&a.params, Tif::Ioc, px, sz);
        if !self.may_send(a.id) {
            return;
        }
        let sent_at = now_ms();
        match exec::place_slice(&env, &d, a.params.sl).await {
            Ok(r) => {
                self.after_send(a.id, &r, sz, next);
            }
            Err(e) if unclear(&e) => {
                self.update_algo(a.id, |x| x.check_from = Some(sent_at));
                self.halt(a.id, AlgoStatus::Paused, &tr!("Antwort der Börse fehlt ({}). Fills werden abgeglichen.", e));
                return;
            }
            Err(e) => {
                self.halt(a.id, AlgoStatus::Paused, &tr!("Slice abgelehnt: {}", e));
                return;
            }
        }
        if self.algo(a.id).map(|x| round_sz(&m, x.params.total - x.filled).is_zero()).unwrap_or(false) {
            self.finish(a.id);
        }
    }

    pub(crate) async fn reconcile(&self, st: &AppState, a: &AlgoOrder) {
        let Some(from) = a.check_from else { return };
        let now = now_ms();
        if now - from < CHECK_DELAY_MS {
            return;
        }
        let buy = a.params.side.is_buy();
        let stray = match (a.params.kind, a.params.limit_px, a.clip_oid) {
            (AlgoKind::Iceberg, Some(lim), None) if !lim.is_zero() => st
                .accounts
                .snapshot
                .read()
                .open_orders
                .iter()
                .find(|o| o.coin == a.coin && o.is_buy == buy && !o.is_trigger && o.timestamp >= from - 2_000 && ((o.limit_px - lim) / lim).abs() < dec!(0.001))
                .map(|o| (o.oid, o.orig_sz)),
            _ => None,
        };
        let skip = stray.map(|s| s.0).or(a.clip_oid);
        let (sz, cost) = st
            .accounts
            .snapshot
            .read()
            .fills
            .iter()
            .filter(|f| f.coin == a.coin && f.is_buy == buy && f.time >= from - 2_000 && f.time <= from + CHECK_WINDOW_MS && Some(f.oid) != skip)
            .fold((Decimal::ZERO, Decimal::ZERO), |(s, c), f| (s + f.sz, c + f.sz * f.px));
        self.update_algo(a.id, |x| {
            x.check_from = None;
            if sz > Decimal::ZERO {
                add_fill(x, sz, cost / sz);
                log(x, tr!("Abgleich: {} nachträglich als gefüllt gezählt", sz));
            } else {
                log(x, tr!("Abgleich: kein Fill gefunden"));
            }
            if let Some((oid, orig)) = stray {
                x.clip_oid = Some(oid);
                x.clip_sz = Some(orig);
                x.clip_filled = Decimal::ZERO;
                x.clip_gone_at = None;
                log(x, tr!("Abgleich: Clip {} liegt im Buch und wird storniert", oid));
            }
        });
        if stray.is_some() {
            self.cancel_clip(st, a.id).await;
        }
    }

    pub(crate) fn settle_clip(&self, st: &AppState, a: &AlgoOrder) -> bool {
        let Some(oid) = a.clip_oid else { return true };
        let snap = st.accounts.snapshot.read();
        if let Some(o) = snap.open_orders.iter().find(|o| o.oid == oid) {
            let done = o.orig_sz - o.sz;
            let px = o.limit_px;
            drop(snap);
            if done > a.clip_filled {
                self.update_algo(a.id, |x| {
                    add_fill(x, done - x.clip_filled, px);
                    x.clip_filled = done;
                });
            }
            return false;
        }
        let (filled, cost) = snap.fills.iter().filter(|f| f.oid == oid).fold((Decimal::ZERO, Decimal::ZERO), |(s, c), f| (s + f.sz, c + f.sz * f.px));
        drop(snap);
        let clip = a.clip_sz.unwrap_or_default();
        let now = now_ms();
        let complete = filled >= clip;
        let waited = a.clip_gone_at.map(|t| now - t > CLIP_GRACE_MS).unwrap_or(false);
        if !complete && !waited {
            if a.clip_gone_at.is_none() {
                self.update_algo(a.id, |x| x.clip_gone_at = Some(now));
            }
            return false;
        }
        let px = if filled.is_zero() { a.params.limit_px.unwrap_or_default() } else { cost / filled };
        let external = self
            .update_algo(a.id, |x| {
                let delta = filled - x.clip_filled;
                if delta > Decimal::ZERO {
                    add_fill(x, delta, px);
                }
                log(x, tr!("Clip erledigt: {} von {}", filled, clip));
                let external = !complete && !x.clip_cancelled;
                x.clip_oid = None;
                x.clip_sz = None;
                x.clip_filled = Decimal::ZERO;
                x.clip_gone_at = None;
                x.clip_cancelled = false;
                external
            })
            .unwrap_or(false);
        if external {
            self.halt(a.id, AlgoStatus::Paused, &tr!("Clip wurde außerhalb von LTX storniert"));
            return false;
        }
        true
    }

    pub(crate) async fn step_iceberg(&self, st: &AppState, a: AlgoOrder) {
        let now = now_ms();
        if a.clip_oid.is_some() && !self.settle_clip(st, &a) {
            return;
        }
        let Some(a) = self.algo(a.id).filter(|x| matches!(x.status, AlgoStatus::Running | AlgoStatus::Waiting)) else { return };
        if now < a.next_at {
            return;
        }
        let core = st.core();
        let settings = st.settings();
        let Some(m) = core.universe.market(&a.params.market_id) else {
            self.halt(a.id, AlgoStatus::Failed, &tr!("Markt nicht mehr verfügbar"));
            return;
        };
        let rest = round_sz(&m, a.params.total - a.filled);
        if rest.is_zero() {
            self.finish(a.id);
            return;
        }
        let Some(lim) = a.params.limit_px else {
            self.halt(a.id, AlgoStatus::Failed, &tr!("Limitpreis fehlt"));
            return;
        };
        let min = min_size(&m, lim);
        if rest < min {
            self.finish_dust(a.id, rest);
            return;
        }
        let sz = iceberg_clip(&m, rest, a.params.visible.unwrap_or(rest), jitter(a.params.jitter_pct), min);
        let tif = if a.params.alo { Tif::Alo } else { Tif::Gtc };
        let book = crate::pro::protect::book(st, &m.id);
        let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: book.as_ref() };
        let d = slice_draft(&a.params, tif, lim, sz);
        if !self.may_send(a.id) {
            return;
        }
        let sent_at = now_ms();
        match exec::place_slice(&env, &d, a.params.sl).await {
            Ok(r) => {
                let (_, _, err, _) = outcome(&r);
                if a.params.alo && err.as_deref().is_some_and(alo_reject) {
                    self.update_algo(a.id, |x| x.errors = 0);
                    self.wait(a.id, &tr!("ALO: Clip würde sofort ausführen"), now + WAIT_MS);
                    return;
                }
                if let Some(oid) = self.after_send(a.id, &r, sz, now) {
                    self.update_algo(a.id, |x| {
                        x.clip_oid = Some(oid);
                        x.clip_sz = Some(sz);
                        x.clip_filled = Decimal::ZERO;
                        x.clip_gone_at = None;
                        x.clip_cancelled = false;
                        let n = x.slices_sent;
                        log(x, tr!("Clip {}: {} @ {} liegt im Buch", n, sz, lim.normalize()));
                    });
                    if !self.may_send(a.id) {
                        self.cancel_clip(st, a.id).await;
                    }
                }
            }
            Err(e) if unclear(&e) => {
                self.update_algo(a.id, |x| x.check_from = Some(sent_at));
                self.halt(a.id, AlgoStatus::Paused, &tr!("Antwort der Börse fehlt ({}). Clip und Fills werden abgeglichen.", e));
                return;
            }
            Err(e) => {
                self.halt(a.id, AlgoStatus::Paused, &tr!("Clip abgelehnt: {}", e));
                return;
            }
        }
        if self.algo(a.id).map(|x| x.clip_oid.is_none() && round_sz(&m, x.params.total - x.filled).is_zero()).unwrap_or(false) {
            self.finish(a.id);
        }
    }

    pub(crate) async fn protect(&self, st: &AppState, a: &AlgoOrder) {
        let Some(sl) = a.params.sl else { return };
        if a.params.reduce_only || a.filled.is_zero() {
            return;
        }
        let now = now_ms();
        if !a.status.open() && now - a.updated >= 120_000 {
            return;
        }
        let Some(pro) = crate::pro::get() else { return };
        let is_long = a.params.side.is_buy();
        let pos_sz = st.accounts.snapshot.read().positions.iter().find(|p| p.market_id == a.params.market_id && p.is_long == is_long).map(|p| p.size);
        let Some(pos_sz) = pos_sz else { return };
        let core = st.core();
        let settings = st.settings();
        let env = Env { hl: &core.hl, uni: &core.universe, acc: &st.accounts, settings: &settings, book: None };
        match a.plan_id {
            None => {
                let mode = a.params.stop_mode.unwrap_or(settings.pro.stop_mode);
                if let Some((id, created)) = pro.adopt(&env, &a.params.market_id, is_long, sl, mode, kind_label(a.params.kind)).await {
                    self.update_algo(a.id, |x| {
                        x.plan_id = Some(id);
                        x.protected_sz = if created { pos_sz } else { Decimal::ZERO };
                        log(x, crate::i18n::text(if created { "Positionsplan mit Stop angelegt" } else { "Bestehender Positionsplan übernommen" }));
                    });
                }
            }
            Some(id) => {
                if pos_sz <= a.protected_sz || now - a.last_fill_at < PROTECT_SETTLE_MS {
                    return;
                }
                match pro.reprotect(&env, id).await {
                    Ok(()) => {
                        self.update_algo(a.id, |x| {
                            x.protected_sz = pos_sz;
                            log(x, tr!("Stop auf {} angepasst", pos_sz));
                        });
                    }
                    Err(e) => {
                        self.update_algo(a.id, |x| log(x, tr!("Stop nicht angepasst: {}", e)));
                    }
                }
            }
        }
    }
}
