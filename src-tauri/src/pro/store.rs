use crate::db::Db;
use crate::error::Result;
use crate::network::Network;
use crate::types::{AutoTemplate, Automation, PlanState, PositionPlan};
use rusqlite::params;

fn state_str(s: PlanState) -> &'static str {
    match s {
        PlanState::Pending => "pending",
        PlanState::Active => "active",
        PlanState::Triggered => "triggered",
        PlanState::Closed => "closed",
    }
}

pub fn insert(db: &Db, plan: &mut PositionPlan) -> Result<()> {
    let data = serde_json::to_string(plan)?;
    let id = db.with(|c| {
        c.execute(
            "INSERT INTO pro_plans (net, account, coin, state, data, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![plan.net.as_str(), plan.account.to_lowercase(), plan.coin, state_str(plan.state), data, plan.updated_at],
        )?;
        Ok(c.last_insert_rowid())
    })?;
    plan.id = id;
    save(db, plan)
}

pub fn save(db: &Db, plan: &PositionPlan) -> Result<()> {
    let data = serde_json::to_string(plan)?;
    db.with(|c| {
        c.execute(
            "UPDATE pro_plans SET state = ?2, data = ?3, updated_at = ?4 WHERE id = ?1",
            params![plan.id, state_str(plan.state), data, plan.updated_at],
        )
    })?;
    Ok(())
}

pub fn load_open(db: &Db, net: Network, account: &str) -> Vec<PositionPlan> {
    db.with(|c| {
        let mut st = c.prepare("SELECT data FROM pro_plans WHERE net = ?1 AND account = ?2 AND state != 'closed' ORDER BY id")?;
        let rows = st.query_map(params![net.as_str(), account.to_lowercase()], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).filter_map(|d| serde_json::from_str::<PositionPlan>(&d).ok()).collect::<Vec<_>>())
    })
    .unwrap_or_default()
}

pub fn load_recent(db: &Db, net: Network, account: &str, limit: u32) -> Vec<PositionPlan> {
    db.with(|c| {
        let mut st = c.prepare("SELECT data FROM pro_plans WHERE net = ?1 AND account = ?2 ORDER BY id DESC LIMIT ?3")?;
        let rows = st.query_map(params![net.as_str(), account.to_lowercase(), limit], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).filter_map(|d| serde_json::from_str::<PositionPlan>(&d).ok()).collect::<Vec<_>>())
    })
    .unwrap_or_default()
}

pub fn templates(db: &Db) -> Vec<AutoTemplate> {
    db.with(|c| {
        let mut st = c.prepare("SELECT id, name, data FROM pro_templates ORDER BY name")?;
        let rows = st
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
            .filter_map(|r| r.ok())
            .filter_map(|(id, name, data)| Some(AutoTemplate { id, name, auto: serde_json::from_str::<Automation>(&data).ok()?.fresh() }))
            .collect();
        Ok(rows)
    })
    .unwrap_or_default()
}

pub fn save_template(db: &Db, name: &str, auto: &Automation) -> Result<()> {
    let data = serde_json::to_string(&auto.fresh())?;
    db.with(|c| {
        c.execute(
            "INSERT INTO pro_templates (name, data) VALUES (?1, ?2) ON CONFLICT(name) DO UPDATE SET data = excluded.data",
            params![name.trim(), data],
        )?;
        Ok(())
    })
}

pub fn delete_template(db: &Db, id: i64) -> Result<()> {
    db.with(|c| {
        c.execute("DELETE FROM pro_templates WHERE id = ?1", params![id])?;
        Ok(())
    })
}
