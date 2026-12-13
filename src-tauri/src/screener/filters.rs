use crate::db::Db;
use crate::error::Result;
use crate::tr;
use crate::types::{CmpOp, ScreenerCol, ScreenerCond, ScreenerFilter};
use rusqlite::params;
use rust_decimal::Decimal;

const BUILTIN_ALARMS: &str = "screener_builtin_alarms";

fn cond(col: ScreenerCol, op: CmpOp, value: Decimal) -> ScreenerCond {
    ScreenerCond { col, op, value }
}

pub fn builtins() -> Vec<ScreenerFilter> {
    let f = |id: i64, name: String, conds: Vec<ScreenerCond>| ScreenerFilter { id, name, conds, alarm: false, builtin: true };
    vec![
        f(-1, tr!("Volumensprung"), vec![cond(ScreenerCol::RelVol, CmpOp::Gte, Decimal::from(3))]),
        f(-2, tr!("Ausbruch aus der Range"), vec![cond(ScreenerCol::Breakout, CmpOp::Gte, Decimal::ONE)]),
        f(-3, tr!("Funding-Extrem"), vec![cond(ScreenerCol::FundingAbs, CmpOp::Gte, Decimal::new(5, 2))]),
        f(-4, tr!("OI-Sprung"), vec![cond(ScreenerCol::OiChg1h, CmpOp::Gte, Decimal::TEN)]),
        f(-5, tr!("Neu gelistet"), vec![cond(ScreenerCol::New, CmpOp::Gte, Decimal::ONE)]),
    ]
}

pub fn load(db: &Db) -> Vec<ScreenerFilter> {
    let on: Vec<i64> = db.get(BUILTIN_ALARMS).ok().flatten().unwrap_or_default();
    let mut out: Vec<ScreenerFilter> = builtins().into_iter().map(|mut f| {
        f.alarm = on.contains(&f.id);
        f
    }).collect();
    let own = db
        .with(|c| {
            let mut st = c.prepare("SELECT id, name, data, alarm FROM screener_filters ORDER BY id")?;
            let rows = st
                .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?)))?
                .filter_map(|r| r.ok())
                .filter_map(|(id, name, data, alarm)| {
                    Some(ScreenerFilter { id, name, conds: serde_json::from_str(&data).ok()?, alarm: alarm != 0, builtin: false })
                })
                .collect::<Vec<_>>();
            Ok(rows)
        })
        .unwrap_or_default();
    out.extend(own);
    out
}

pub fn save(db: &Db, f: &ScreenerFilter) -> Result<()> {
    let data = serde_json::to_string(&f.conds)?;
    db.with(|c| {
        if f.id > 0 {
            c.execute("UPDATE screener_filters SET name = ?2, data = ?3, alarm = ?4 WHERE id = ?1", params![f.id, f.name.trim(), data, f.alarm as i64])?;
        } else {
            c.execute("INSERT INTO screener_filters (name, data, alarm) VALUES (?1, ?2, ?3)", params![f.name.trim(), data, f.alarm as i64])?;
        }
        Ok(())
    })
}

pub fn delete(db: &Db, id: i64) -> Result<()> {
    db.with(|c| {
        c.execute("DELETE FROM screener_filters WHERE id = ?1", params![id])?;
        Ok(())
    })
}

pub fn set_alarm(db: &Db, id: i64, on: bool) -> Result<()> {
    if id < 0 {
        let mut list: Vec<i64> = db.get(BUILTIN_ALARMS).ok().flatten().unwrap_or_default();
        list.retain(|x| *x != id);
        if on {
            list.push(id);
        }
        return db.set(BUILTIN_ALARMS, &list);
    }
    db.with(|c| {
        c.execute("UPDATE screener_filters SET alarm = ?2 WHERE id = ?1", params![id, on as i64])?;
        Ok(())
    })
}
