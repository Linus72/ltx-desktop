use crate::network::Network;
use crate::types::{ConnIssue, ConnStatus, ConnectionInfo};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::Message;

const PING_EVERY: Duration = Duration::from_secs(25);
const PONG_TIMEOUT: Duration = Duration::from_secs(15);
const STALE_AFTER: Duration = Duration::from_secs(12);
const BACKOFF_MIN: Duration = Duration::from_millis(500);
const BACKOFF_MAX: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
pub enum WsEvent {
    Data(Arc<Value>),
    Reconnected,
}

enum Cmd {
    Subscribe { key: String, sub: Value, id: u64, tx: mpsc::UnboundedSender<WsEvent> },
    Unsubscribe { key: String, id: u64 },
    Post { id: u64, request: Value, reply: tokio::sync::oneshot::Sender<Value> },
    Retry,
}

pub struct Subscription {
    key: String,
    id: u64,
    cmd: mpsc::UnboundedSender<Cmd>,
    pub rx: mpsc::UnboundedReceiver<WsEvent>,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        let _ = self.cmd.send(Cmd::Unsubscribe { key: self.key.clone(), id: self.id });
    }
}

#[derive(Clone)]
pub struct WsManager {
    cmd: mpsc::UnboundedSender<Cmd>,
    state: watch::Receiver<ConnectionInfo>,
    next_id: Arc<AtomicU64>,
}

pub fn sub_key(sub: &Value) -> String {
    let mut parts: Vec<String> = Vec::new();
    let ty = sub.get("type").and_then(|v| v.as_str()).unwrap_or("?");
    parts.push(ty.to_string());
    if let Some(obj) = sub.as_object() {
        let mut keys: Vec<_> = obj.keys().filter(|k| *k != "type").collect();
        keys.sort();
        for k in keys {
            let v = &obj[k];
            let s = v.as_str().map(|s| s.to_lowercase()).unwrap_or_else(|| v.to_string());
            parts.push(format!("{k}={s}"));
        }
    }
    parts.join("|")
}

impl WsManager {
    pub fn start(network: Network) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (state_tx, state_rx) = watch::channel(ConnectionInfo {
            status: ConnStatus::Connecting,
            latency_ms: None,
            network,
            stale: false,
            reconnects: 0,
            issue: None,
        });
        tokio::spawn(run(network, cmd_rx, state_tx));
        Self { cmd: cmd_tx, state: state_rx, next_id: Arc::new(AtomicU64::new(1)) }
    }

    pub fn subscribe(&self, sub: Value) -> Subscription {
        let key = sub_key(&sub);
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::unbounded_channel();
        let _ = self.cmd.send(Cmd::Subscribe { key: key.clone(), sub, id, tx });
        Subscription { key, id, cmd: self.cmd.clone(), rx }
    }

    pub async fn post(&self, request: Value) -> Option<Value> {
        self.post_timeout(request, Duration::from_secs(10)).await
    }

    pub async fn post_timeout(&self, request: Value, timeout: Duration) -> Option<Value> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.cmd.send(Cmd::Post { id, request, reply: tx }).ok()?;
        tokio::time::timeout(timeout, rx).await.ok()?.ok()
    }

    pub fn reconnect(&self) {
        let _ = self.cmd.send(Cmd::Retry);
    }

    pub fn is_connected(&self) -> bool {
        let s = self.state.borrow();
        s.status == ConnStatus::Connected && !s.stale
    }

    pub fn state(&self) -> watch::Receiver<ConnectionInfo> {
        self.state.clone()
    }
}

struct SubEntry {
    sub: Value,
    listeners: Vec<(u64, mpsc::UnboundedSender<WsEvent>)>,
}

fn matches(entry_key: &str, channel: &str, data: &Value) -> bool {
    let mut it = entry_key.split('|');
    let ty = it.next().unwrap_or("");
    let sub_type = match channel {
        "user" => "userEvents",
        "activeSpotAssetCtx" => "activeAssetCtx",
        other => other,
    };
    if ty != sub_type {
        return false;
    }
    let probe = match data {
        Value::Array(a) => a.first(),
        other => Some(other),
    };
    for kv in it {
        let Some((k, v)) = kv.split_once('=') else { continue };
        let field = match k {
            "coin" => probe.and_then(|d| d.get("coin").or_else(|| d.get("s"))),
            "interval" => probe.and_then(|d| d.get("i")),
            "user" => probe.and_then(|d| d.get("user")),
            "dex" => probe.and_then(|d| d.get("dex")),
            _ => None,
        };
        if let Some(f) = field.and_then(|f| f.as_str()) {
            if f.to_lowercase() != v {
                return false;
            }
        }
    }
    true
}

async fn run(network: Network, mut cmd_rx: mpsc::UnboundedReceiver<Cmd>, state: watch::Sender<ConnectionInfo>) {
    let mut subs: HashMap<String, SubEntry> = HashMap::new();
    let mut pending_posts: HashMap<u64, tokio::sync::oneshot::Sender<Value>> = HashMap::new();
    let mut backoff = BACKOFF_MIN;
    let mut reconnects: u32 = 0;
    let mut first = true;

    loop {
        state.send_modify(|s| {
            s.status = ConnStatus::Connecting;
            s.stale = true;
        });
        let conn = tokio::time::timeout(Duration::from_secs(12), open(network)).await;
        let ws = match conn {
            Ok(Ok(ws)) => ws,
            other => {
                let reason = match other {
                    Ok(Err(e)) => e,
                    _ => "Timeout".into(),
                };
                let issue = if resolves(network).await { ConnIssue::Unreachable } else { ConnIssue::Dns };
                tracing::warn!(%reason, ?issue, "WebSocket-Verbindung fehlgeschlagen");
                state.send_modify(|s| {
                    s.status = ConnStatus::Disconnected;
                    s.issue = Some(issue);
                });
                let deadline = tokio::time::sleep(backoff);
                tokio::pin!(deadline);
                let mut retry = false;
                loop {
                    tokio::select! {
                        _ = &mut deadline => break,
                        c = cmd_rx.recv() => match c {
                            Some(Cmd::Retry) => {
                                retry = true;
                                break;
                            }
                            Some(c) => apply_offline(&mut subs, &mut pending_posts, c),
                            None => return,
                        }
                    }
                }
                backoff = if retry { BACKOFF_MIN } else { (backoff * 2).min(BACKOFF_MAX) };
                continue;
            }
        };
        backoff = BACKOFF_MIN;
        let (mut sink, mut stream) = ws.split();
        tracing::info!(net = network.as_str(), "WebSocket verbunden");

        let mut ok = true;
        for e in subs.values() {
            let msg = json!({ "method": "subscribe", "subscription": e.sub });
            if sink.send(Message::Text(msg.to_string().into())).await.is_err() {
                ok = false;
                break;
            }
        }
        if !ok {
            continue;
        }
        if !first {
            reconnects += 1;
            for e in subs.values() {
                for (_, tx) in &e.listeners {
                    let _ = tx.send(WsEvent::Reconnected);
                }
            }
        }
        first = false;
        state.send_modify(|s| {
            s.status = ConnStatus::Connected;
            s.stale = false;
            s.reconnects = reconnects;
            s.issue = None;
        });

        let mut ping_timer = tokio::time::interval(PING_EVERY);
        ping_timer.tick().await;
        let mut ping_sent: Option<Instant> = None;
        let mut last_data = Instant::now();
        let mut stale_timer = tokio::time::interval(Duration::from_secs(2));

        'conn: loop {
            tokio::select! {
                _ = ping_timer.tick() => {
                    if let Some(sent) = ping_sent {
                        if sent.elapsed() > PONG_TIMEOUT {
                            tracing::warn!("Pong blieb aus, baue Verbindung neu auf");
                            break 'conn;
                        }
                    }
                    ping_sent = Some(Instant::now());
                    if sink.send(Message::Text(json!({"method":"ping"}).to_string().into())).await.is_err() {
                        break 'conn;
                    }
                }
                _ = stale_timer.tick() => {
                    let stale = !subs.is_empty() && last_data.elapsed() > STALE_AFTER;
                    if state.borrow().stale != stale {
                        state.send_modify(|s| s.stale = stale);
                    }
                }
                c = cmd_rx.recv() => {
                    let Some(c) = c else { return };
                    match c {
                        Cmd::Subscribe { key, sub, id, tx } => {
                            let entry = subs.entry(key).or_insert_with(|| SubEntry { sub: sub.clone(), listeners: Vec::new() });
                            let fresh = entry.listeners.is_empty();
                            entry.listeners.push((id, tx));
                            if fresh {
                                let msg = json!({ "method": "subscribe", "subscription": sub });
                                if sink.send(Message::Text(msg.to_string().into())).await.is_err() { break 'conn; }
                            }
                        }
                        Cmd::Unsubscribe { key, id } => {
                            if let Some(entry) = subs.get_mut(&key) {
                                entry.listeners.retain(|(i, _)| *i != id);
                                if entry.listeners.is_empty() {
                                    let msg = json!({ "method": "unsubscribe", "subscription": entry.sub });
                                    subs.remove(&key);
                                    if sink.send(Message::Text(msg.to_string().into())).await.is_err() { break 'conn; }
                                }
                            }
                        }
                        Cmd::Post { id, request, reply } => {
                            pending_posts.insert(id, reply);
                            let msg = json!({ "method": "post", "id": id, "request": request });
                            if sink.send(Message::Text(msg.to_string().into())).await.is_err() { break 'conn; }
                        }
                        Cmd::Retry => {}
                    }
                }
                m = stream.next() => {
                    let text = match m {
                        Some(Ok(Message::Text(t))) => t,
                        Some(Ok(Message::Ping(p))) => { let _ = sink.send(Message::Pong(p)).await; continue; }
                        Some(Ok(Message::Close(_))) | None => break 'conn,
                        Some(Ok(_)) => continue,
                        Some(Err(e)) => { tracing::warn!(error = %e, "WebSocket-Lesefehler"); break 'conn; }
                    };
                    let Ok(v) = serde_json::from_str::<Value>(&text) else { continue };
                    let channel = v.get("channel").and_then(|c| c.as_str()).unwrap_or("");
                    match channel {
                        "pong" => {
                            if let Some(sent) = ping_sent.take() {
                                let ms = sent.elapsed().as_millis() as u64;
                                state.send_modify(|s| s.latency_ms = Some(ms));
                            }
                        }
                        "subscriptionResponse" => {}
                        "error" => tracing::warn!(msg = %v, "WebSocket meldet Fehler"),
                        "post" => {
                            let data = v.get("data");
                            let id = data.and_then(|d| d.get("id")).and_then(|i| i.as_u64());
                            if let (Some(id), Some(d)) = (id, data) {
                                if let Some(tx) = pending_posts.remove(&id) {
                                    let _ = tx.send(d.get("response").cloned().unwrap_or(Value::Null));
                                }
                            }
                        }
                        _ => {
                            last_data = Instant::now();
                            let data = Arc::new(v.get("data").cloned().unwrap_or(Value::Null));
                            for (key, e) in subs.iter_mut() {
                                if matches(key, channel, &data) {
                                    e.listeners.retain(|(_, tx)| tx.send(WsEvent::Data(data.clone())).is_ok());
                                }
                            }
                        }
                    }
                }
            }
        }
        tracing::info!("WebSocket getrennt, Reconnect folgt");
        pending_posts.clear();
        state.send_modify(|s| {
            s.status = ConnStatus::Disconnected;
            s.stale = true;
        });
        tokio::time::sleep(backoff).await;
        backoff = (backoff * 2).min(BACKOFF_MAX);
    }
}

async fn resolves(network: Network) -> bool {
    crate::dns::resolve(network.host(), 443).await.map(|a| !a.is_empty()).unwrap_or(false)
}

type WsStream = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn open(network: Network) -> Result<WsStream, String> {
    let addrs = crate::dns::resolve(network.host(), 443).await.map_err(|e| e.to_string())?;
    let mut last = String::from("keine Adresse");
    for addr in addrs {
        let tcp = match tokio::time::timeout(Duration::from_secs(5), tokio::net::TcpStream::connect(addr)).await {
            Ok(Ok(s)) => s,
            Ok(Err(e)) => {
                last = e.to_string();
                continue;
            }
            Err(_) => {
                last = "Timeout".into();
                continue;
            }
        };
        let _ = tcp.set_nodelay(true);
        return tokio_tungstenite::client_async_tls_with_config(network.ws_url(), tcp, None, None)
            .await
            .map(|(ws, _)| ws)
            .map_err(|e| e.to_string());
    }
    Err(last)
}

fn apply_offline(
    subs: &mut HashMap<String, SubEntry>,
    pending: &mut HashMap<u64, tokio::sync::oneshot::Sender<Value>>,
    c: Cmd,
) {
    match c {
        Cmd::Subscribe { key, sub, id, tx } => {
            subs.entry(key).or_insert_with(|| SubEntry { sub, listeners: Vec::new() }).listeners.push((id, tx));
        }
        Cmd::Unsubscribe { key, id } => {
            if let Some(e) = subs.get_mut(&key) {
                e.listeners.retain(|(i, _)| *i != id);
                if e.listeners.is_empty() {
                    subs.remove(&key);
                }
            }
        }
        Cmd::Post { reply, .. } => {
            drop(reply);
            let _ = pending;
        }
        Cmd::Retry => {}
    }
}
