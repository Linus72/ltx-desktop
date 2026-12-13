use crate::error::{AppError, Result};
use crate::market::universe::now_ms;
use crate::state::AppState;
use crate::types::{RemoteSettings, TelegramStatus};
use parking_lot::{Mutex, RwLock};
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio::sync::mpsc;

pub mod cmd;

const API: &str = "https://api.telegram.org";
const POLL_SECS: u64 = 25;
const MAX_AGE_SECS: i64 = 120;
const MAX_LEN: usize = 4000;
const SEND_TRIES: u32 = 30;

static SVC: OnceLock<Arc<Telegram>> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlarmKind {
    Stop,
    Emergency,
    Disconnect,
    Screener,
    DailyLimit,
}

struct TgErr {
    msg: String,
    retry_after: Option<u64>,
    network: bool,
}

pub struct Telegram {
    http: reqwest::Client,
    app: OnceLock<AppHandle>,
    token: RwLock<Option<String>>,
    status: RwLock<TelegramStatus>,
    out: mpsc::UnboundedSender<String>,
    rx: Mutex<Option<mpsc::UnboundedReceiver<String>>>,
    pub(crate) flat_pending: Mutex<Option<i64>>,
}

pub fn init() -> Arc<Telegram> {
    SVC.get_or_init(|| {
        let (out, rx) = mpsc::unbounded_channel();
        let token = crate::keys::telegram_load().ok();
        let http = reqwest::Client::builder().https_only(true).connect_timeout(Duration::from_secs(10)).build().unwrap_or_default();
        Arc::new(Telegram {
            http,
            app: OnceLock::new(),
            status: RwLock::new(TelegramStatus { has_token: token.is_some(), ..Default::default() }),
            token: RwLock::new(token),
            out,
            rx: Mutex::new(Some(rx)),
            flat_pending: Mutex::new(None),
        })
    })
    .clone()
}

pub fn get() -> Option<Arc<Telegram>> {
    SVC.get().cloned()
}

pub fn alarm(kind: AlarmKind, title: &str, body: &str) {
    if let Some(t) = get() {
        t.alarm(kind, title, body);
    }
}

pub(crate) fn accept_chat(allowed: Option<i64>, from: i64) -> bool {
    allowed == Some(from)
}

pub(crate) fn fresh(date_s: i64, now_ms: i64) -> bool {
    now_ms / 1000 - date_s <= MAX_AGE_SECS
}

pub(crate) fn chunks(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for line in text.lines() {
        if cur.chars().count() + line.chars().count() + 1 > MAX_LEN && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        let line: String = line.chars().take(MAX_LEN).collect();
        if !cur.is_empty() {
            cur.push('\n');
        }
        cur.push_str(&line);
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

impl Telegram {
    pub fn start(self: &Arc<Self>, app: AppHandle) {
        if self.app.set(app).is_err() {
            return;
        }
        let me = self.clone();
        tauri::async_runtime::spawn(async move { me.poll().await });
        if let Some(rx) = self.rx.lock().take() {
            let me = self.clone();
            tauri::async_runtime::spawn(async move { me.sender(rx).await });
        }
    }

    pub(crate) fn app(&self) -> Option<&AppHandle> {
        self.app.get()
    }

    fn remote(&self) -> RemoteSettings {
        self.app.get().map(|a| a.state::<AppState>().settings().remote).unwrap_or_default()
    }

    pub fn status(&self) -> TelegramStatus {
        self.status.read().clone()
    }

    async fn call(&self, token: &str, method: &str, body: Value, timeout: Duration) -> std::result::Result<Value, TgErr> {
        let url = format!("{API}/bot{token}/{method}");
        let resp = self.http.post(url).timeout(timeout).json(&body).send().await.map_err(|e| TgErr {
            msg: crate::tr!("Telegram nicht erreichbar: {}", e.without_url()),
            retry_after: None,
            network: true,
        })?;
        let v: Value = resp.json().await.map_err(|e| TgErr { msg: crate::tr!("Telegram-Antwort unlesbar: {}", e.without_url()), retry_after: None, network: true })?;
        if v.get("ok").and_then(|b| b.as_bool()) == Some(true) {
            return Ok(v.get("result").cloned().unwrap_or(Value::Null));
        }
        Err(TgErr {
            msg: format!("Telegram: {}", v.get("description").and_then(|d| d.as_str()).unwrap_or(crate::i18n::text("unbekannter Fehler"))),
            retry_after: v.pointer("/parameters/retry_after").and_then(|r| r.as_u64()),
            network: false,
        })
    }

    fn fail(&self, e: &TgErr) {
        tracing::warn!(error = %e.msg, "Telegram");
        self.status.write().last_error = Some(e.msg.clone());
    }

    fn ok(&self) {
        let mut s = self.status.write();
        s.last_ok = Some(now_ms());
        s.last_error = None;
    }

    fn set_polling(&self, on: bool) {
        self.status.write().polling = on;
    }

    async fn poll(self: Arc<Self>) {
        let mut offset: Option<i64> = None;
        let mut active: Option<String> = None;
        let mut backoff = 2u64;
        loop {
            let rs = self.remote();
            let token = self.token.read().clone();
            let chat = rs.chat_id;
            let (Some(token), true) = (token, rs.telegram && crate::license::active()) else {
                self.set_polling(false);
                active = None;
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            };
            if active.as_deref() != Some(token.as_str()) {
                match self.call(&token, "getUpdates", json!({ "offset": -1, "timeout": 0 }), Duration::from_secs(15)).await {
                    Ok(v) => {
                        offset = v.as_array().and_then(|a| a.iter().filter_map(|u| u.get("update_id")?.as_i64()).max()).map(|id| id + 1);
                        active = Some(token.clone());
                        backoff = 2;
                    }
                    Err(e) => {
                        self.fail(&e);
                        tokio::time::sleep(Duration::from_secs(e.retry_after.unwrap_or(backoff))).await;
                        backoff = (backoff * 2).min(60);
                        continue;
                    }
                }
            }
            self.set_polling(true);
            let mut body = json!({ "timeout": POLL_SECS, "allowed_updates": ["message"] });
            if let Some(o) = offset {
                body["offset"] = json!(o);
            }
            match self.call(&token, "getUpdates", body, Duration::from_secs(POLL_SECS + 15)).await {
                Ok(v) => {
                    backoff = 2;
                    self.ok();
                    for u in v.as_array().into_iter().flatten() {
                        if let Some(id) = u.get("update_id").and_then(|x| x.as_i64()) {
                            offset = Some(id + 1);
                        }
                        if let Some(m) = u.get("message") {
                            self.on_message(m, chat).await;
                        }
                    }
                }
                Err(e) => {
                    self.fail(&e);
                    tokio::time::sleep(Duration::from_secs(e.retry_after.unwrap_or(backoff))).await;
                    backoff = (backoff * 2).min(60);
                }
            }
        }
    }

    async fn on_message(self: &Arc<Self>, m: &Value, chat: Option<i64>) {
        let Some(from) = m.pointer("/chat/id").and_then(|x| x.as_i64()) else { return };
        if !accept_chat(chat, from) {
            let mut s = self.status.write();
            if chat.is_none() && s.foreign_chat_id.is_none() {
                let c = m.get("chat");
                let get = |k: &str| c.and_then(|c| c.get(k)).and_then(|v| v.as_str()).filter(|v| !v.is_empty());
                let name = get("username").map(|u| format!("@{u}")).or_else(|| get("title").map(str::to_string)).or_else(|| get("first_name").map(str::to_string));
                s.foreign_chat_id = Some(from);
                s.foreign_chat_name = name;
            }
            return;
        }
        let date = m.get("date").and_then(|d| d.as_i64()).unwrap_or(0);
        if !fresh(date, now_ms()) {
            return;
        }
        let Some(text) = m.get("text").and_then(|t| t.as_str()) else { return };
        let reply = cmd::handle(self, text).await;
        self.send(&reply);
    }

    pub fn send(&self, text: &str) {
        for c in chunks(text) {
            let _ = self.out.send(c);
        }
    }

    async fn sender(self: Arc<Self>, mut rx: mpsc::UnboundedReceiver<String>) {
        while let Some(text) = rx.recv().await {
            let mut tries = 0;
            loop {
                let rs = self.remote();
                let token = self.token.read().clone();
                let (Some(token), true, Some(chat)) = (token, rs.telegram, rs.chat_id) else { break };
                match self.call(&token, "sendMessage", json!({ "chat_id": chat, "text": text }), Duration::from_secs(20)).await {
                    Ok(_) => {
                        self.ok();
                        break;
                    }
                    Err(e) => {
                        self.fail(&e);
                        tries += 1;
                        if (!e.network && e.retry_after.is_none()) || tries >= SEND_TRIES {
                            break;
                        }
                        tokio::time::sleep(Duration::from_secs(e.retry_after.unwrap_or(10))).await;
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(1100)).await;
        }
    }

    pub fn alarm(&self, kind: AlarmKind, title: &str, body: &str) {
        let rs = self.remote();
        if !rs.telegram || rs.chat_id.is_none() || self.token.read().is_none() || !crate::license::active() {
            return;
        }
        let on = match kind {
            AlarmKind::Stop => rs.alarm_stop,
            AlarmKind::Emergency => rs.alarm_emergency,
            AlarmKind::Disconnect => rs.alarm_disconnect,
            AlarmKind::Screener => rs.alarm_screener,
            AlarmKind::DailyLimit => rs.alarm_daily_limit,
        };
        if on {
            let net = self.app.get().map(|a| a.state::<AppState>().core().net.as_str()).unwrap_or("");
            self.send(&crate::tr!("LTX-Alarm ({}): {}\n{}", net, title, body));
        }
    }

    pub async fn set_token_from_clipboard(&self) -> Result<TelegramStatus> {
        let token = crate::keys::read_clipboard_bot_token()?;
        let me = self.call(&token, "getMe", json!({}), Duration::from_secs(15)).await.map_err(|e| AppError::Invalid(e.msg))?;
        crate::keys::telegram_store(&token)?;
        *self.token.write() = Some(token);
        let mut s = self.status.write();
        s.has_token = true;
        s.bot_name = me.get("username").and_then(|u| u.as_str()).map(|u| format!("@{u}"));
        s.last_error = None;
        Ok(s.clone())
    }

    pub fn delete_token(&self) -> Result<TelegramStatus> {
        crate::keys::telegram_delete()?;
        *self.token.write() = None;
        let mut s = self.status.write();
        *s = TelegramStatus::default();
        Ok(s.clone())
    }

    pub fn test(&self) -> Result<()> {
        let rs = self.remote();
        if self.token.read().is_none() {
            return Err(AppError::Invalid(crate::tr!("Kein Bot-Token hinterlegt")));
        }
        if !rs.telegram || rs.chat_id.is_none() {
            return Err(AppError::Invalid(crate::tr!("Telegram einschalten und Chat-ID eintragen")));
        }
        self.send(&crate::tr!("LTX: Testnachricht. Die Fernbedienung ist verbunden. /hilfe zeigt alle Befehle."));
        Ok(())
    }
}
