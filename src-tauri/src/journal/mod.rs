pub mod stats;

use crate::tr;
use crate::db::Db;
use crate::error::Result;
use crate::exchange::Exchange;
use crate::hl::Hyperliquid;
use crate::hub::Hub;
use crate::network::Network;
use crate::types::{AppEvent, Fill, JournalTrade, MarketCtx, OpenOrder, TradeIntent, TradeSnapshot};
use parking_lot::Mutex;
use rusqlite::{params, OptionalExtension};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

static JOURNAL: OnceLock<Arc<Journal>> = OnceLock::new();

pub fn init(db: Arc<Db>, hub: Arc<Hub>) -> Arc<Journal> {
    JOURNAL.get_or_init(|| Arc::new(Journal { db, hub, open: Mutex::new(HashMap::new()), intents: Mutex::new(HashMap::new()) })).clone()
}

pub fn get() -> Option<Arc<Journal>> {
    JOURNAL.get().cloned()
}

#[cfg(test)]
pub fn for_test(db: Arc<Db>, hub: Arc<Hub>) -> Journal {
    Journal { db, hub, open: Mutex::new(HashMap::new()), intents: Mutex::new(HashMap::new()) }
}

type Key = (String, String, String);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Row {
    t: JournalTrade,
    cur: Decimal,
    closed_pnl: Decimal,
    exit_qty: Decimal,
    exit_notional: Decimal,
    last_oid: u64,
    #[serde(skip)]
    flushed_at: i64,
}

pub struct Journal {
    db: Arc<Db>,
    hub: Arc<Hub>,
    open: Mutex<HashMap<Key, Row>>,
    intents: Mutex<HashMap<Key, TradeIntent>>,
}

fn now_ms() -> i64 {
    crate::market::universe::now_ms()
}

fn is_perp(f: &Fill) -> bool {
    f.market_id.as_deref().map(|m| m.starts_with("perp:")).unwrap_or(false)
}

fn snap_interval(duration_ms: i64) -> (&'static str, i64) {
    const M: i64 = 60_000;
    match duration_ms {
        d if d <= 2 * 60 * M => ("1m", M),
        d if d <= 12 * 60 * M => ("5m", 5 * M),
        d if d <= 3 * 24 * 60 * M => ("15m", 15 * M),
        _ => ("1h", 60 * M),
    }
}

impl Journal {
    fn key(net: Network, acc: &str, coin: &str) -> Key {
        (net.as_str().to_string(), acc.to_lowercase(), coin.to_string())
    }

    fn cursor_key(net: Network, acc: &str) -> String {
        format!("journal_cursor:{}:{}", net.as_str(), acc.to_lowercase())
    }

    fn ensure_loaded(&self, net: Network, acc: &str) {
        let acc = acc.to_lowercase();
        let mut open = self.open.lock();
        if open.keys().any(|k| k.0 == net.as_str() && k.1 == acc) {
            return;
        }
        let rows: Vec<(i64, String)> = self
            .db
            .with(|c| {
                let mut st = c.prepare("SELECT id, data FROM journal WHERE net = ?1 AND account = ?2 AND open = 1")?;
                let it = st.query_map(params![net.as_str(), acc], |r| Ok((r.get(0)?, r.get(1)?)))?;
                it.collect()
            })
            .unwrap_or_default();
        for (id, data) in rows {
            if let Ok(mut row) = serde_json::from_str::<Row>(&data) {
                row.t.id = id;
                open.insert((net.as_str().to_string(), acc.clone(), row.t.coin.clone()), row);
            }
        }
    }

    fn save(&self, net: Network, acc: &str, row: &mut Row) -> Result<()> {
        let data = serde_json::to_string(&row).unwrap_or_default();
        let acc = acc.to_lowercase();
        if row.t.id == 0 {
            let id = self.db.with(|c| {
                c.execute(
                    "INSERT INTO journal (net, account, coin, open, opened_at, closed_at, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![net.as_str(), acc, row.t.coin, row.t.open, row.t.opened_at, row.t.closed_at, data],
                )?;
                Ok(c.last_insert_rowid())
            })?;
            row.t.id = id;
            let data = serde_json::to_string(&row).unwrap_or_default();
            self.db.with(|c| c.execute("UPDATE journal SET data = ?1 WHERE id = ?2", params![data, id]))?;
        } else {
            self.db.with(|c| {
                c.execute(
                    "UPDATE journal SET open = ?1, closed_at = ?2, data = ?3 WHERE id = ?4",
                    params![row.t.open, row.t.closed_at, data, row.t.id],
                )
            })?;
        }
        row.flushed_at = now_ms();
        Ok(())
    }

    fn load_row(&self, id: i64) -> Option<(Network, String, Row)> {
        let (net, acc, data): (String, String, String) = self
            .db
            .with(|c| {
                c.query_row("SELECT net, account, data FROM journal WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                    .optional()
            })
            .ok()??;
        let mut row: Row = serde_json::from_str(&data).ok()?;
        row.t.id = id;
        let net = if net == "mainnet" { Network::Mainnet } else { Network::Testnet };
        Some((net, acc, row))
    }

    pub fn set_intent(&self, net: Network, acc: &str, coin: &str, intent: TradeIntent) {
        self.intents.lock().insert(Self::key(net, acc, coin), intent);
    }

    fn take_intent(&self, key: &Key, at: i64) -> Option<TradeIntent> {
        let i = self.intents.lock().remove(key)?;
        (at - i.time < 30 * 60_000).then_some(i)
    }

    pub fn on_fills(self: &Arc<Self>, hl: Arc<Hyperliquid>, acc: &str, fills: &[Fill], open_orders: &[OpenOrder]) {
        let net = hl.network();
        self.ensure_loaded(net, acc);
        let ck = Self::cursor_key(net, acc);
        let cursor: (i64, u64) = self.db.get(&ck).ok().flatten().unwrap_or((0, 0));
        let mut list: Vec<&Fill> = fills.iter().filter(|f| is_perp(f) && (f.time, f.tid) > cursor).collect();
        if list.is_empty() {
            return;
        }
        list.sort_by_key(|f| (f.time, f.tid));
        let mut opened = Vec::new();
        let mut closed = Vec::new();
        for f in &list {
            self.apply(net, acc, f, open_orders, &mut opened, &mut closed);
        }
        if let Some(last) = list.last() {
            let _ = self.db.set(&ck, &(last.time, last.tid));
        }
        for id in opened {
            let (me, hl) = (self.clone(), hl.clone());
            tokio::spawn(async move { me.snapshot_task(hl, id, false).await });
        }
        for id in closed {
            let (me, hl, acc) = (self.clone(), hl.clone(), acc.to_string());
            tokio::spawn(async move { me.finish_close(hl, &acc, id).await });
        }
        self.hub.emit(AppEvent::JournalChanged);
    }

    #[allow(clippy::too_many_arguments)]
    fn open_new(&self, net: Network, acc: &str, f: &Fill, qty: Decimal, is_long: bool, fee: Decimal, orders: &[OpenOrder]) -> Row {
        let key = Self::key(net, acc, &f.coin);
        let intent = self.take_intent(&key, f.time).unwrap_or_default();
        let stop = intent.stop.or_else(|| {
            orders
                .iter()
                .filter(|o| o.coin == f.coin && o.is_trigger && o.is_buy != is_long && o.order_type.contains("Stop"))
                .filter_map(|o| o.trigger_px)
                .next()
        });
        let target = intent.target.or_else(|| {
            orders
                .iter()
                .filter(|o| o.coin == f.coin && o.is_trigger && o.is_buy != is_long && o.order_type.contains("Take"))
                .filter_map(|o| o.trigger_px)
                .next()
        });
        let risk = intent.risk_usd.or_else(|| stop.map(|s| (f.px - s).abs() * qty)).filter(|r| *r > Decimal::ZERO);
        Row {
            t: JournalTrade {
                market_id: f.market_id.clone().unwrap_or_default(),
                coin: f.coin.clone(),
                is_long,
                size: qty,
                entry_px: f.px,
                stop_px: stop,
                target_px: target,
                risk_usd: risk,
                fees: fee,
                opened_at: f.time,
                setup: intent.setup,
                open: true,
                tilt: intent.tilt,
                ..Default::default()
            },
            cur: qty,
            ..Default::default()
        }
    }

    pub(crate) fn apply(&self, net: Network, acc: &str, f: &Fill, orders: &[OpenOrder], opened: &mut Vec<i64>, closed: &mut Vec<i64>) {
        let key = Self::key(net, acc, &f.coin);
        let signed = if f.is_buy { f.sz } else { -f.sz };
        let start = f.start_position;
        let end = start + signed;
        let existing = self.open.lock().remove(&key);
        let mut row = match existing {
            Some(r) => r,
            None => {
                if start.is_zero() {
                    let mut r = self.open_new(net, acc, f, f.sz, f.is_buy, f.fee, orders);
                    if self.save(net, acc, &mut r).is_ok() {
                        opened.push(r.t.id);
                    }
                    self.open.lock().insert(key, r);
                } else if !end.is_zero() && (end > Decimal::ZERO) != (start > Decimal::ZERO) {
                    let qty = end.abs();
                    let fee = f.fee * qty / f.sz;
                    let mut r = self.open_new(net, acc, f, qty, end > Decimal::ZERO, fee, orders);
                    if self.save(net, acc, &mut r).is_ok() {
                        opened.push(r.t.id);
                    }
                    self.open.lock().insert(key, r);
                }
                return;
            }
        };
        row.cur = start.abs();
        row.last_oid = f.oid;
        if f.is_buy == row.t.is_long {
            let total = row.cur + f.sz;
            if !total.is_zero() {
                row.t.entry_px = (row.t.entry_px * row.cur + f.px * f.sz) / total;
            }
            row.cur = total;
            row.t.size = row.t.size.max(total);
            row.t.fees += f.fee;
            let _ = self.save(net, acc, &mut row);
            self.open.lock().insert(key, row);
            return;
        }
        let closing = f.sz.min(row.cur);
        let share = if f.sz.is_zero() { Decimal::ONE } else { closing / f.sz };
        row.closed_pnl += f.closed_pnl;
        row.t.fees += f.fee * share;
        row.exit_qty += closing;
        row.exit_notional += f.px * closing;
        row.cur -= closing;
        if f.liquidation {
            row.t.exit_reason = Some("Liquidation".into());
        }
        if row.cur.is_zero() || end.is_zero() {
            row.t.open = false;
            row.t.closed_at = Some(f.time);
            if !row.exit_qty.is_zero() {
                row.t.exit_px = Some(row.exit_notional / row.exit_qty);
            }
            let pnl = row.closed_pnl - row.t.fees + row.t.funding;
            row.t.pnl_usd = Some(pnl);
            row.t.r = row.t.risk_usd.filter(|r| !r.is_zero()).map(|r| (pnl / r).round_dp(4));
            let _ = self.save(net, acc, &mut row);
            closed.push(row.t.id);
            let rest = f.sz - closing;
            if rest > Decimal::ZERO {
                let mut r = self.open_new(net, acc, f, rest, f.is_buy, f.fee * (Decimal::ONE - share), orders);
                if self.save(net, acc, &mut r).is_ok() {
                    opened.push(r.t.id);
                }
                self.open.lock().insert(key, r);
            }
        } else {
            let _ = self.save(net, acc, &mut row);
            self.open.lock().insert(key, row);
        }
    }

    pub fn on_marks(&self, net: Network, items: &[(String, MarketCtx)]) {
        let marks: HashMap<&str, Decimal> = items.iter().filter_map(|(id, c)| Some((id.as_str(), c.mark_px?))).collect();
        if marks.is_empty() {
            return;
        }
        let now = now_ms();
        let mut to_save = Vec::new();
        {
            let mut open = self.open.lock();
            for (k, row) in open.iter_mut().filter(|(k, _)| k.0 == net.as_str()) {
                let Some(mark) = marks.get(row.t.market_id.as_str()) else { continue };
                let dir = if row.t.is_long { Decimal::ONE } else { -Decimal::ONE };
                let u = (*mark - row.t.entry_px) * row.cur * dir;
                let mut changed = false;
                if u < row.t.mae_usd {
                    row.t.mae_usd = u.round_dp(2);
                    changed = true;
                }
                if u > row.t.mfe_usd {
                    row.t.mfe_usd = u.round_dp(2);
                    changed = true;
                }
                if changed && now - row.flushed_at > 30_000 {
                    to_save.push((k.1.clone(), row.clone()));
                    row.flushed_at = now;
                }
            }
        }
        for (acc, mut row) in to_save {
            let _ = self.save(net, &acc, &mut row);
        }
    }

    async fn finish_close(self: Arc<Self>, hl: Arc<Hyperliquid>, acc: &str, id: i64) {
        let Some((net, acc_db, mut row)) = self.load_row(id) else { return };
        let (from, to) = (row.t.opened_at, row.t.closed_at.unwrap_or_else(now_ms));
        if let Ok(v) = hl.info.post(json!({ "type": "userFunding", "user": acc, "startTime": from, "endTime": to + 1 }), 0).await {
            let sum: Decimal = v
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|e| {
                    let d = e.get("delta")?;
                    (d.get("coin")?.as_str()? == row.t.coin).then(|| d.get("usdc")?.as_str()?.parse::<Decimal>().ok())?
                })
                .sum();
            row.t.funding = sum.round_dp(6);
            let pnl = row.closed_pnl - row.t.fees + row.t.funding;
            row.t.pnl_usd = Some(pnl);
            row.t.r = row.t.risk_usd.filter(|r| !r.is_zero()).map(|r| (pnl / r).round_dp(4));
        }
        if row.t.exit_reason.is_none() {
            let kind = hl
                .info
                .post(json!({ "type": "orderStatus", "user": acc, "oid": row.last_oid }), 0)
                .await
                .ok()
                .and_then(|v| v.pointer("/order/order/orderType").and_then(|t| t.as_str()).map(|s| s.to_string()))
                .unwrap_or_default();
            row.t.exit_reason = Some(
                if kind.contains("Stop") {
                    "Stop"
                } else if kind.contains("Take") {
                    "Ziel"
                } else {
                    "Manuell"
                }
                .into(),
            );
        }
        let _ = self.save(net, &acc_db, &mut row);
        let recent = row.t.closed_at.map(|c| crate::market::universe::now_ms() - c < 10 * 60_000).unwrap_or(false);
        let emergency = crate::pro::get().map(|e| e.is_emergency_oid(row.last_oid)).unwrap_or(false);
        if recent && !emergency && row.t.exit_reason.as_deref() == Some("Stop") {
            let pnl = row.t.pnl_usd.map(|p| format!("Ergebnis {} $", p.round_dp(2))).unwrap_or_default();
            let r = row.t.r.map(|r| format!(" ({} R)", r.round_dp(2))).unwrap_or_default();
            crate::remote::alarm(crate::remote::AlarmKind::Stop, "Stop ausgelöst", &format!("{}: Position per Stop geschlossen. {pnl}{r}", row.t.coin));
        }
        if let Some(g) = crate::trading::guard::engine() {
            g.on_trade_closed(net, &acc_db);
        }
        self.hub.emit(AppEvent::JournalChanged);
        self.snapshot_task(hl, id, true).await;
    }

    async fn snapshot_task(self: Arc<Self>, hl: Arc<Hyperliquid>, id: i64, exit: bool) {
        let Some((_, _, row)) = self.load_row(id) else { return };
        let end = if exit { row.t.closed_at.unwrap_or_else(now_ms) } else { row.t.opened_at };
        let (iv, step) = snap_interval(end - row.t.opened_at);
        let start = row.t.opened_at - 80 * step;
        let stop_at = (end + 20 * step).min(now_ms());
        let Ok(candles) = hl.candles(&row.t.coin, iv, start, stop_at).await else { return };
        let snap = TradeSnapshot {
            interval: iv.into(),
            candles,
            entry: Some(row.t.entry_px),
            stop: row.t.stop_px,
            target: row.t.target_px,
            exit: if exit { row.t.exit_px } else { None },
        };
        let json = serde_json::to_string(&snap).unwrap_or_default();
        let col = if exit { "snap_exit" } else { "snap_entry" };
        let _ = self.db.with(|c| c.execute(&format!("UPDATE journal SET {col} = ?1 WHERE id = ?2"), params![json, id]));
        self.hub.emit(AppEvent::JournalChanged);
    }

    pub fn trades(db: &Db, net: Network, acc: &str, from: i64, to: i64) -> Vec<JournalTrade> {
        db.with(|c| {
            let mut st = c.prepare(
                "SELECT id, data, snap_entry IS NOT NULL, snap_exit IS NOT NULL FROM journal
                 WHERE net = ?1 AND account = ?2 AND (opened_at BETWEEN ?3 AND ?4 OR closed_at BETWEEN ?3 AND ?4 OR open = 1)
                 ORDER BY opened_at DESC",
            )?;
            let it = st.query_map(params![net.as_str(), acc.to_lowercase(), from, to], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, bool>(2)?, r.get::<_, bool>(3)?))
            })?;
            Ok(it
                .filter_map(|x| x.ok())
                .filter_map(|(id, data, se, sx)| {
                    let mut row: Row = serde_json::from_str(&data).ok()?;
                    row.t.id = id;
                    row.t.has_entry_snap = se;
                    row.t.has_exit_snap = sx;
                    Some(row.t)
                })
                .collect())
        })
        .unwrap_or_default()
    }

    pub fn update(&self, id: i64, setup: Option<String>, note: String) -> Result<()> {
        let Some((net, acc, mut row)) = self.load_row(id) else {
            return Err(crate::error::AppError::Invalid(tr!("Trade nicht gefunden")));
        };
        row.t.setup = setup.filter(|s| !s.trim().is_empty());
        row.t.note = note;
        if let Some(r) = self.open.lock().values_mut().find(|r| r.t.id == id) {
            r.t.setup = row.t.setup.clone();
            r.t.note = row.t.note.clone();
        }
        self.save(net, &acc, &mut row)?;
        self.hub.emit(AppEvent::JournalChanged);
        Ok(())
    }

    /// Hängt eine Zeile an die Notiz des neuesten Trades eines Coins (Automationen, Stops).
    pub fn append_note(&self, net: Network, acc: &str, coin: &str, text: &str) {
        let now = crate::market::universe::now_ms();
        let Some(t) = Self::trades(&self.db, net, acc, now - 7 * 86_400_000, now).into_iter().find(|t| t.coin == coin) else {
            return;
        };
        let stamp = chrono::Local::now().format("%d.%m. %H:%M").to_string();
        let note = if t.note.is_empty() { format!("{stamp} {text}") } else { format!("{}\n{stamp} {text}", t.note) };
        let _ = self.update(t.id, t.setup.clone(), note);
    }

    pub fn snapshot(&self, id: i64, exit: bool) -> Option<TradeSnapshot> {
        let col = if exit { "snap_exit" } else { "snap_entry" };
        let s: Option<String> = self
            .db
            .with(|c| c.query_row(&format!("SELECT {col} FROM journal WHERE id = ?1"), [id], |r| r.get(0)).optional())
            .ok()??;
        serde_json::from_str(&s?).ok()
    }

    pub fn setups(&self) -> Vec<String> {
        self.db
            .with(|c| {
                let mut st = c.prepare("SELECT name FROM setups ORDER BY created_at")?;
                let it = st.query_map([], |r| r.get(0))?;
                it.collect()
            })
            .unwrap_or_default()
    }

    pub fn add_setup(&self, name: &str) -> Result<()> {
        let n = name.trim();
        if n.is_empty() {
            return Err(crate::error::AppError::Invalid(tr!("Name fehlt")));
        }
        self.db.with(|c| c.execute("INSERT OR IGNORE INTO setups (name, created_at) VALUES (?1, ?2)", params![n, now_ms()]))?;
        Ok(())
    }

    pub fn rename_setup(&self, old: &str, new: Option<&str>) -> Result<()> {
        if let Some(n) = new {
            self.add_setup(n)?;
        }
        self.db.with(|c| c.execute("DELETE FROM setups WHERE name = ?1", [old]))?;
        let ids: Vec<(i64, String)> = self.db.with(|c| {
            let mut st = c.prepare("SELECT id, data FROM journal")?;
            let it = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            it.collect()
        })?;
        for (id, data) in ids {
            let Ok(mut row) = serde_json::from_str::<Row>(&data) else { continue };
            if row.t.setup.as_deref() == Some(old) {
                row.t.id = id;
                row.t.setup = new.map(|s| s.trim().to_string());
                let data = serde_json::to_string(&row).unwrap_or_default();
                self.db.with(|c| c.execute("UPDATE journal SET data = ?1 WHERE id = ?2", params![data, id]))?;
                if let Some(r) = self.open.lock().values_mut().find(|r| r.t.id == id) {
                    r.t.setup = row.t.setup.clone();
                }
            }
        }
        self.hub.emit(AppEvent::JournalChanged);
        Ok(())
    }

    pub fn save_report(&self, net: Network, acc: &str, day: &str, md: &str) -> Result<()> {
        self.db.with(|c| {
            c.execute(
                "INSERT OR REPLACE INTO reports (net, account, day, md, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![net.as_str(), acc.to_lowercase(), day, md, now_ms()],
            )
        })?;
        Ok(())
    }
}
