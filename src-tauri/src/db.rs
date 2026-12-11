use crate::error::Result;
use crate::network::Network;
use crate::types::{Candle, StoredMarket};
use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};
use std::path::Path;

pub struct Db {
    conn: Mutex<Connection>,
}

const SCHEMA: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
CREATE TABLE IF NOT EXISTS markets (
  net TEXT NOT NULL, id TEXT NOT NULL, data TEXT NOT NULL,
  first_seen INTEGER NOT NULL, last_seen INTEGER NOT NULL, delisted INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (net, id)
);
CREATE TABLE IF NOT EXISTS candles (
  net TEXT NOT NULL, coin TEXT NOT NULL, interval TEXT NOT NULL, t INTEGER NOT NULL,
  o TEXT NOT NULL, h TEXT NOT NULL, l TEXT NOT NULL, c TEXT NOT NULL, v TEXT NOT NULL, n INTEGER NOT NULL,
  PRIMARY KEY (net, coin, interval, t)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS favorites (
  net TEXT NOT NULL, id TEXT NOT NULL, PRIMARY KEY (net, id)
);
CREATE TABLE IF NOT EXISTS alerts (
  id INTEGER PRIMARY KEY AUTOINCREMENT, net TEXT NOT NULL, data TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS kv (
  key TEXT PRIMARY KEY, value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS journal (
  id INTEGER PRIMARY KEY AUTOINCREMENT, net TEXT NOT NULL, account TEXT NOT NULL, coin TEXT NOT NULL,
  open INTEGER NOT NULL, opened_at INTEGER NOT NULL, closed_at INTEGER, data TEXT NOT NULL,
  snap_entry TEXT, snap_exit TEXT
);
CREATE INDEX IF NOT EXISTS journal_acc ON journal (net, account, opened_at);
CREATE TABLE IF NOT EXISTS setups (
  name TEXT PRIMARY KEY, created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS pro_plans (
  id INTEGER PRIMARY KEY AUTOINCREMENT, net TEXT NOT NULL, account TEXT NOT NULL, coin TEXT NOT NULL,
  state TEXT NOT NULL, data TEXT NOT NULL, updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS pro_plans_acc ON pro_plans (net, account, state);
CREATE TABLE IF NOT EXISTS exec_records (
  net TEXT NOT NULL, account TEXT NOT NULL, oid INTEGER NOT NULL, market_id TEXT NOT NULL, coin TEXT NOT NULL, kind TEXT NOT NULL,
  is_buy INTEGER NOT NULL, mid TEXT, spread_bps TEXT, sent_at INTEGER NOT NULL, PRIMARY KEY (net, account, oid)
);
CREATE TABLE IF NOT EXISTS exec_fills (
  net TEXT NOT NULL, account TEXT NOT NULL, tid INTEGER NOT NULL, time INTEGER NOT NULL, oid INTEGER NOT NULL, market_id TEXT,
  coin TEXT NOT NULL, kind TEXT NOT NULL, is_buy INTEGER NOT NULL, px TEXT NOT NULL, sz TEXT NOT NULL, notional TEXT NOT NULL,
  crossed INTEGER NOT NULL, fee_usd TEXT NOT NULL, reference TEXT, spread_bps TEXT, slip_bps TEXT, slip_usd TEXT, delay_ms INTEGER,
  PRIMARY KEY (net, account, tid, time)
);
CREATE INDEX IF NOT EXISTS exec_fills_time ON exec_fills (net, account, time);
CREATE TABLE IF NOT EXISTS calendar (
  id INTEGER PRIMARY KEY AUTOINCREMENT, time INTEGER NOT NULL, title TEXT NOT NULL, kind TEXT NOT NULL, markets TEXT NOT NULL, created INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS calendar_time ON calendar (time);
CREATE TABLE IF NOT EXISTS pro_algos (
  id INTEGER PRIMARY KEY AUTOINCREMENT, net TEXT NOT NULL, account TEXT NOT NULL, status TEXT NOT NULL, data TEXT NOT NULL, updated INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS pro_pairs (
  id INTEGER PRIMARY KEY AUTOINCREMENT, net TEXT NOT NULL, account TEXT NOT NULL, status TEXT NOT NULL, data TEXT NOT NULL, updated INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS screener_filters (
  id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, data TEXT NOT NULL, alarm INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS pro_templates (
  id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL UNIQUE, data TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS reports (
  net TEXT NOT NULL, account TEXT NOT NULL, day TEXT NOT NULL, md TEXT NOT NULL, created_at INTEGER NOT NULL,
  PRIMARY KEY (net, account, day)
);
"#;

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    pub fn with<R>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<R>) -> Result<R> {
        Ok(f(&self.conn.lock())?)
    }

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let c = self.conn.lock();
        let v: Option<String> = c
            .query_row("SELECT value FROM kv WHERE key = ?1", [key], |r| r.get(0))
            .optional()?;
        Ok(match v {
            Some(s) => serde_json::from_str(&s).ok(),
            None => None,
        })
    }

    pub fn set<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let s = serde_json::to_string(value)?;
        self.conn.lock().execute(
            "INSERT INTO kv (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, s],
        )?;
        Ok(())
    }

    pub fn delete(&self, key: &str) -> Result<()> {
        self.conn.lock().execute("DELETE FROM kv WHERE key = ?1", [key])?;
        Ok(())
    }

    pub fn load_markets(&self, net: Network) -> Result<Vec<StoredMarket>> {
        let c = self.conn.lock();
        let mut st = c.prepare("SELECT data, first_seen, last_seen, delisted FROM markets WHERE net = ?1")?;
        let rows = st.query_map([net.as_str()], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (data, first_seen, last_seen, delisted) = row?;
            if let Ok(market) = serde_json::from_str(&data) {
                out.push(StoredMarket { market, first_seen, last_seen, delisted: delisted != 0 });
            }
        }
        Ok(out)
    }

    pub fn upsert_markets(&self, net: Network, markets: &[StoredMarket]) -> Result<()> {
        let mut c = self.conn.lock();
        let tx = c.transaction()?;
        {
            let mut st = tx.prepare(
                "INSERT INTO markets (net, id, data, first_seen, last_seen, delisted) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(net, id) DO UPDATE SET data = excluded.data, last_seen = excluded.last_seen, delisted = excluded.delisted",
            )?;
            for m in markets {
                let data = serde_json::to_string(&m.market)?;
                st.execute(params![net.as_str(), m.market.id, data, m.first_seen, m.last_seen, m.delisted as i64])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_candles(&self, net: Network, coin: &str, interval: &str, from: i64, to: i64) -> Result<Vec<Candle>> {
        let c = self.conn.lock();
        let mut st = c.prepare(
            "SELECT t, o, h, l, c, v, n FROM candles WHERE net = ?1 AND coin = ?2 AND interval = ?3 AND t >= ?4 AND t <= ?5 ORDER BY t",
        )?;
        let rows = st.query_map(params![net.as_str(), coin, interval, from, to], |r| {
            Ok(Candle {
                t: r.get(0)?,
                o: r.get::<_, String>(1)?.parse().unwrap_or_default(),
                h: r.get::<_, String>(2)?.parse().unwrap_or_default(),
                l: r.get::<_, String>(3)?.parse().unwrap_or_default(),
                c: r.get::<_, String>(4)?.parse().unwrap_or_default(),
                v: r.get::<_, String>(5)?.parse().unwrap_or_default(),
                n: r.get(6)?,
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn store_candles(&self, net: Network, coin: &str, interval: &str, candles: &[Candle]) -> Result<()> {
        let mut c = self.conn.lock();
        let tx = c.transaction()?;
        {
            let mut st = tx.prepare(
                "INSERT OR REPLACE INTO candles (net, coin, interval, t, o, h, l, c, v, n) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            )?;
            for k in candles {
                st.execute(params![
                    net.as_str(), coin, interval, k.t,
                    k.o.to_string(), k.h.to_string(), k.l.to_string(), k.c.to_string(), k.v.to_string(), k.n
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn clear_candles(&self) -> Result<()> {
        self.conn.lock().execute("DELETE FROM candles", [])?;
        Ok(())
    }

    pub fn favorites(&self, net: Network) -> Result<Vec<String>> {
        let c = self.conn.lock();
        let mut st = c.prepare("SELECT id FROM favorites WHERE net = ?1")?;
        let rows = st.query_map([net.as_str()], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn set_favorite(&self, net: Network, id: &str, on: bool) -> Result<()> {
        let c = self.conn.lock();
        if on {
            c.execute("INSERT OR IGNORE INTO favorites (net, id) VALUES (?1, ?2)", params![net.as_str(), id])?;
        } else {
            c.execute("DELETE FROM favorites WHERE net = ?1 AND id = ?2", params![net.as_str(), id])?;
        }
        Ok(())
    }

    pub fn alerts<T: DeserializeOwned>(&self, net: Network) -> Result<Vec<(i64, T)>> {
        let c = self.conn.lock();
        let mut st = c.prepare("SELECT id, data FROM alerts WHERE net = ?1 ORDER BY id")?;
        let rows = st.query_map([net.as_str()], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        Ok(rows
            .filter_map(|r| r.ok())
            .filter_map(|(id, d)| serde_json::from_str(&d).ok().map(|v| (id, v)))
            .collect())
    }

    pub fn insert_alert<T: Serialize>(&self, net: Network, alert: &T) -> Result<i64> {
        let c = self.conn.lock();
        c.execute("INSERT INTO alerts (net, data) VALUES (?1, ?2)", params![net.as_str(), serde_json::to_string(alert)?])?;
        Ok(c.last_insert_rowid())
    }

    pub fn update_alert<T: Serialize>(&self, id: i64, alert: &T) -> Result<()> {
        self.conn
            .lock()
            .execute("UPDATE alerts SET data = ?2 WHERE id = ?1", params![id, serde_json::to_string(alert)?])?;
        Ok(())
    }

    pub fn delete_alert(&self, id: i64) -> Result<()> {
        self.conn.lock().execute("DELETE FROM alerts WHERE id = ?1", [id])?;
        Ok(())
    }
}
