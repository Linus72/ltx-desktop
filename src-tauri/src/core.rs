use crate::tr;
use crate::db::Db;
use crate::exchange::Exchange;
use crate::hl::Hyperliquid;
use crate::hub::Hub;
use crate::market::alerts::Alerts;
use crate::market::universe::{self, UniverseService};
use crate::network::Network;
use crate::types::{AppEvent, MarketCtx, Notice, NoticeLevel};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tauri::AppHandle;

pub struct Core {
    pub net: Network,
    pub ex: Arc<dyn Exchange>,
    pub hl: Arc<Hyperliquid>,
    pub universe: Arc<UniverseService>,
    pub alerts: Arc<Alerts>,
    tasks: Mutex<Vec<tokio::task::JoinHandle<()>>>,
}

impl Core {
    pub fn start(net: Network, db: Arc<Db>, hub: Arc<Hub>, app: AppHandle) -> Arc<Self> {
        let hl = Arc::new(Hyperliquid::new(net));
        let ex: Arc<dyn Exchange> = hl.clone();
        let universe = Arc::new(UniverseService::new(&db, net));
        let alerts = Arc::new(Alerts::new(db.clone(), net));
        let core = Arc::new(Self {
            net,
            ex: ex.clone(),
            hl,
            universe: universe.clone(),
            alerts: alerts.clone(),
            tasks: Mutex::new(Vec::new()),
        });

        let pending: Arc<Mutex<HashMap<String, MarketCtx>>> = Arc::default();
        let p2 = pending.clone();
        let hub_ctx = hub.clone();
        let flush = tokio::spawn(async move {
            let mut t = tokio::time::interval(Duration::from_millis(100));
            loop {
                t.tick().await;
                let items: Vec<_> = p2.lock().drain().collect();
                if !items.is_empty() {
                    hub_ctx.emit(AppEvent::Ctxs(items));
                }
            }
        });

        let hub_diff = hub.clone();
        let hub_alert = hub.clone();
        let hub_err = hub.clone();
        let db3 = db.clone();
        let app3 = app.clone();
        let db2 = db.clone();
        let app2 = app.clone();
        let uni = universe::spawn(
            universe.clone(),
            ex.clone(),
            db.clone(),
            move |diff, initial| {
                if !initial && diff.added.is_empty() && diff.delisted.is_empty() {
                    return;
                }
                let listed: Vec<&str> = diff.added.iter().map(|s| s.as_str()).filter(|id| !id.starts_with("outcome:")).collect();
                let settings: crate::types::Settings = db2.get("settings").ok().flatten().unwrap_or_default();
                if settings.listing_notify && !listed.is_empty() {
                    let body = listed.iter().map(|id| id.split_once(':').map(|x| x.1).unwrap_or(id)).collect::<Vec<_>>().join(", ");
                    crate::notify::send(&app2, &tr!("Neue Märkte gelistet"), &body);
                    hub_diff.emit(AppEvent::Notice(Notice {
                        level: NoticeLevel::Info,
                        title: tr!("Neue Märkte"),
                        body,
                    }));
                }
                hub_diff.emit(AppEvent::UniverseChanged(diff));
            },
            move |items| {
                if let Some(j) = crate::journal::get() {
                    j.on_marks(net, &items);
                }
                let fired = alerts.check(&items);
                if !fired.is_empty() {
                    let settings: crate::types::Settings = db3.get("settings").ok().flatten().unwrap_or_default();
                    for a in &fired {
                        let name = a.market_id.split(':').skip(1).collect::<Vec<_>>().join(":");
                        let note = if a.note.is_empty() { String::new() } else { format!(" · {}", a.note) };
                        let body = if a.above {
                            tr!("{} über {}{}", name, a.price, note)
                        } else {
                            tr!("{} unter {}{}", name, a.price, note)
                        };
                        if settings.alert_notify {
                            crate::notify::send(&app3, &tr!("Preisalarm"), &body);
                        }
                        hub_alert.emit(AppEvent::Notice(Notice { level: NoticeLevel::Warning, title: tr!("Preisalarm"), body }));
                    }
                    hub_alert.emit(AppEvent::AlertsChanged);
                }
                let mut p = pending.lock();
                for (id, c) in items {
                    p.insert(id, c);
                }
            },
            move |err| {
                hub_err.emit(AppEvent::Notice(Notice {
                    level: NoticeLevel::Warning,
                    title: tr!("Märkte nicht ladbar"),
                    body: tr!("{}. Es werden die zwischengespeicherten Märkte genutzt.", err),
                }));
            },
        );

        let mut conn = ex.connection();
        let hub_conn = hub.clone();
        let conn_task = tokio::spawn(async move {
            loop {
                let info = conn.borrow_and_update().clone();
                hub_conn.emit(AppEvent::Connection(info));
                if conn.changed().await.is_err() {
                    break;
                }
            }
        });

        core.tasks.lock().extend([flush, uni, conn_task]);
        core
    }

    pub fn stop(&self) {
        for t in self.tasks.lock().drain(..) {
            t.abort();
        }
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        self.stop();
    }
}
