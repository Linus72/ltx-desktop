use crate::db::Db;
use crate::error::Result;
use crate::network::Network;
use crate::types::{AlgoOrder, Pair, PairStatus};
use rusqlite::params;

fn pair_status(s: PairStatus) -> &'static str {
    match s {
        PairStatus::Opening => "opening",
        PairStatus::Open => "open",
        PairStatus::Closing => "closing",
        PairStatus::Closed => "closed",
        PairStatus::Failed => "failed",
    }
}

pub fn insert_algo(db: &Db, a: &mut AlgoOrder) -> Result<()> {
    let data = serde_json::to_string(a)?;
    let id = db.with(|c| {
        c.execute(
            "INSERT INTO pro_algos (net, account, status, data, updated) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![a.net.as_str(), a.account.to_lowercase(), a.status.as_str(), data, a.updated],
        )?;
        Ok(c.last_insert_rowid())
    })?;
    a.id = id;
    save_algo(db, a)
}

pub fn save_algo(db: &Db, a: &AlgoOrder) -> Result<()> {
    let data = serde_json::to_string(a)?;
    db.with(|c| {
        c.execute("UPDATE pro_algos SET status = ?2, data = ?3, updated = ?4 WHERE id = ?1", params![a.id, a.status.as_str(), data, a.updated])
    })?;
    Ok(())
}

pub fn load_algos(db: &Db, net: Network, account: &str) -> Vec<AlgoOrder> {
    db.with(|c| {
        let mut st = c.prepare(
            "SELECT data FROM pro_algos WHERE net = ?1 AND account = ?2 AND (status IN ('running','waiting','paused','restart') OR id IN (SELECT id FROM pro_algos WHERE net = ?1 AND account = ?2 ORDER BY id DESC LIMIT 20)) ORDER BY id",
        )?;
        let rows = st.query_map(params![net.as_str(), account.to_lowercase()], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).filter_map(|d| serde_json::from_str::<AlgoOrder>(&d).ok()).collect::<Vec<_>>())
    })
    .unwrap_or_default()
}

pub fn insert_pair(db: &Db, p: &mut Pair) -> Result<()> {
    let data = serde_json::to_string(p)?;
    let id = db.with(|c| {
        c.execute(
            "INSERT INTO pro_pairs (net, account, status, data, updated) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![p.net.as_str(), p.account.to_lowercase(), pair_status(p.status), data, p.updated],
        )?;
        Ok(c.last_insert_rowid())
    })?;
    p.id = id;
    save_pair(db, p)
}

pub fn save_pair(db: &Db, p: &Pair) -> Result<()> {
    let data = serde_json::to_string(p)?;
    db.with(|c| {
        c.execute("UPDATE pro_pairs SET status = ?2, data = ?3, updated = ?4 WHERE id = ?1", params![p.id, pair_status(p.status), data, p.updated])
    })?;
    Ok(())
}

pub fn load_pairs(db: &Db, net: Network, account: &str) -> Vec<Pair> {
    db.with(|c| {
        let mut st = c.prepare(
            "SELECT data FROM pro_pairs WHERE net = ?1 AND account = ?2 AND (status IN ('opening','open','closing') OR id IN (SELECT id FROM pro_pairs WHERE net = ?1 AND account = ?2 ORDER BY id DESC LIMIT 20)) ORDER BY id",
        )?;
        let rows = st.query_map(params![net.as_str(), account.to_lowercase()], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).filter_map(|d| serde_json::from_str::<Pair>(&d).ok()).collect::<Vec<_>>())
    })
    .unwrap_or_default()
}
