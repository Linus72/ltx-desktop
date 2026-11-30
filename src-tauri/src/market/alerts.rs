use crate::db::Db;
use crate::error::Result;
use crate::market::universe::now_ms;
use crate::network::Network;
use crate::types::{Alert, MarketCtx};
use parking_lot::RwLock;
use rust_decimal::Decimal;
use std::sync::Arc;

pub struct Alerts {
    db: Arc<Db>,
    net: Network,
    list: RwLock<Vec<Alert>>,
}

impl Alerts {
    pub fn new(db: Arc<Db>, net: Network) -> Self {
        let list = db
            .alerts::<Alert>(net)
            .unwrap_or_default()
            .into_iter()
            .map(|(id, mut a)| {
                a.id = id;
                a
            })
            .collect();
        Self { db, net, list: RwLock::new(list) }
    }

    pub fn list(&self) -> Vec<Alert> {
        self.list.read().clone()
    }

    pub fn add(&self, market_id: &str, price: Decimal, note: String, mark: Option<Decimal>) -> Result<Alert> {
        let mut a = Alert {
            id: 0,
            market_id: market_id.to_string(),
            above: mark.map(|m| price > m).unwrap_or(true),
            price,
            note,
            created_at: now_ms(),
            triggered_at: None,
            active: true,
        };
        a.id = self.db.insert_alert(self.net, &a)?;
        self.list.write().push(a.clone());
        Ok(a)
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.db.delete_alert(id)?;
        self.list.write().retain(|a| a.id != id);
        Ok(())
    }

    pub fn check(&self, items: &[(String, MarketCtx)]) -> Vec<Alert> {
        let mut fired = Vec::new();
        {
            let mut list = self.list.write();
            for a in list.iter_mut().filter(|a| a.active) {
                let Some(mark) = items.iter().find(|(id, _)| *id == a.market_id).and_then(|(_, c)| c.mark_px) else { continue };
                if (a.above && mark >= a.price) || (!a.above && mark <= a.price) {
                    a.active = false;
                    a.triggered_at = Some(now_ms());
                    fired.push(a.clone());
                }
            }
        }
        for a in &fired {
            let _ = self.db.update_alert(a.id, a);
        }
        fired
    }
}
