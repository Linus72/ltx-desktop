use crate::tr;
use crate::account::AccountManager;
use crate::error::{AppError, Result};
use crate::hl::Hyperliquid;
use crate::trading::user_actions::UserSigner;
use crate::types::{AccountInfo, UserAction, WalletMode};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::io::Read as _;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub const PORT: u16 = 47821;
const TIMEOUT: Duration = Duration::from_secs(300);

const INDEX: &str = include_str!("bridge/index.html");
const APP_JS: &str = include_str!("bridge/app.js");
const APP_CSS: &str = include_str!("bridge/app.css");
const MARK: &str = include_str!("../../assets/logo/ltx-mark.svg");

pub enum Job {
    Agent { label: String },
    User(UserAction),
}

pub enum Outcome {
    Account(AccountInfo),
    Done(String),
}

fn token() -> Result<String> {
    let mut b = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .map_err(|e| AppError::Other(tr!("Zufall nicht verfügbar: {}", e)))?;
    Ok(hex::encode(b))
}

struct Req {
    method: String,
    path: String,
    host: String,
    origin: Option<String>,
    body: Vec<u8>,
}

async fn read_req(s: &mut TcpStream) -> Option<Req> {
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    let head_end = loop {
        let n = tokio::time::timeout(Duration::from_secs(5), s.read(&mut tmp)).await.ok()?.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        if buf.len() > 65_536 {
            return None;
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split_whitespace();
    let method = first.next()?.to_string();
    let path = first.next()?.to_string();
    let (mut host, mut origin, mut len) = (String::new(), None, 0usize);
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            match k.trim().to_ascii_lowercase().as_str() {
                "host" => host = v.trim().to_string(),
                "origin" => origin = Some(v.trim().to_string()),
                "content-length" => len = v.trim().parse().unwrap_or(0),
                _ => {}
            }
        }
    }
    if len > 65_536 {
        return None;
    }
    let mut body = buf[head_end..].to_vec();
    while body.len() < len {
        let n = tokio::time::timeout(Duration::from_secs(5), s.read(&mut tmp)).await.ok()?.ok()?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&tmp[..n]);
    }
    body.truncate(len);
    Some(Req { method, path, host, origin, body })
}

async fn respond(s: &mut TcpStream, status: &str, ctype: &str, body: &str) {
    let msg = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self'; frame-ancestors 'none'\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = s.write_all(msg.as_bytes()).await;
    let _ = s.shutdown().await;
}

async fn json_reply(s: &mut TcpStream, status: &str, v: Value) {
    respond(s, status, "application/json", &v.to_string()).await;
}

fn open_browser(url: &str) {
    let chrome = std::process::Command::new("/usr/bin/open").args(["-a", "Google Chrome", url]).status();
    if !matches!(chrome, Ok(s) if s.success()) {
        let _ = std::process::Command::new("/usr/bin/open").arg(url).status();
    }
}

pub async fn run(
    job: Job,
    hl: Arc<Hyperliquid>,
    acc: Arc<AccountManager>,
    us: Arc<UserSigner>,
    cancel_slot: &Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
) -> Result<Outcome> {
    let listener = TcpListener::bind(("127.0.0.1", PORT))
        .await
        .map_err(|_| AppError::Other(tr!("Port {} ist belegt. Läuft schon eine Phantom-Anfrage?", PORT)))?;
    let tok = token()?;
    let origin = format!("http://127.0.0.1:{PORT}");
    let host = format!("127.0.0.1:{PORT}");
    let (title, summary) = match &job {
        Job::Agent { .. } => (
            tr!("LTX mit Phantom verbinden"),
            tr!("Phantom signiert einmalig die Freigabe eines lokalen Agent-Keys. Danach handelt LTX ohne weitere Rückfragen."),
        ),
        Job::User(_) => (tr!("Aktion mit Phantom bestätigen"), tr!("LTX braucht für diese Aktion die Signatur deines Hauptkontos.")),
    };
    let lang = if crate::i18n::english() { "en" } else { "de" };
    let (ctx, mut crx) = tokio::sync::oneshot::channel();
    *cancel_slot.lock() = Some(ctx);
    open_browser(&format!("{origin}/#{tok}"));

    let mut request_id: Option<String> = None;
    let deadline = tokio::time::sleep(TIMEOUT);
    tokio::pin!(deadline);
    let result = loop {
        let (mut s, _) = tokio::select! {
            _ = &mut deadline => break Err(AppError::Other(tr!("Zeit abgelaufen, keine Signatur von Phantom erhalten"))),
            _ = &mut crx => break Err(AppError::Other(tr!("Abgebrochen"))),
            a = listener.accept() => match a { Ok(x) => x, Err(_) => continue },
        };
        let Some(req) = read_req(&mut s).await else { continue };
        if req.host != host {
            respond(&mut s, "403 Forbidden", "text/plain", "forbidden").await;
            continue;
        }
        match (req.method.as_str(), req.path.split('?').next().unwrap_or("")) {
            ("GET", "/") => respond(&mut s, "200 OK", "text/html; charset=utf-8", INDEX).await,
            ("GET", "/app.js") => respond(&mut s, "200 OK", "text/javascript; charset=utf-8", APP_JS).await,
            ("GET", "/app.css") => respond(&mut s, "200 OK", "text/css; charset=utf-8", APP_CSS).await,
            ("GET", "/mark.svg") => respond(&mut s, "200 OK", "image/svg+xml", MARK).await,
            ("POST", path) => {
                if req.origin.as_deref() != Some(origin.as_str()) {
                    respond(&mut s, "403 Forbidden", "text/plain", "forbidden").await;
                    continue;
                }
                let body: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
                if body.get("token").and_then(|t| t.as_str()) != Some(tok.as_str()) {
                    json_reply(&mut s, "403 Forbidden", json!({ "error": tr!("Ungültiges Token") })).await;
                    continue;
                }
                match path {
                    "/info" => json_reply(&mut s, "200 OK", json!({ "title": title, "summary": summary, "lang": lang })).await,
                    "/cancel" => {
                        json_reply(&mut s, "200 OK", json!({ "ok": true })).await;
                        break Err(AppError::Other(tr!("Im Browser abgebrochen")));
                    }
                    "/prepare" => {
                        let address = body.get("address").and_then(|a| a.as_str()).unwrap_or("").to_lowercase();
                        let chain_id = body.get("chainId").and_then(|c| c.as_u64()).unwrap_or(1);
                        let prepared = match &job {
                            Job::Agent { label } => acc.prepare_agent(hl.network(), &address, chain_id, label, WalletMode::Phantom),
                            Job::User(action) => {
                                let main = acc.active().map(|a| a.account.address).unwrap_or_default();
                                if main != address {
                                    Err(AppError::Invalid(tr!(
                                        "In Phantom ist {} aktiv, das Konto in LTX ist {}. Bitte in Phantom das richtige Konto wählen.",
                                        address,
                                        main
                                    )))
                                } else {
                                    us.prepare(&hl, &acc, chain_id, action)
                                }
                            }
                        };
                        match prepared {
                            Ok(r) => {
                                request_id = Some(r.request_id.clone());
                                json_reply(&mut s, "200 OK", json!({ "typedData": r.typed_data, "summary": r.summary })).await;
                            }
                            Err(e) => json_reply(&mut s, "400 Bad Request", json!({ "error": e.to_string() })).await,
                        }
                    }
                    "/result" => {
                        let (Some(rid), Some(sig)) = (request_id.clone(), body.get("signature").and_then(|x| x.as_str())) else {
                            json_reply(&mut s, "400 Bad Request", json!({ "error": tr!("Signatur fehlt") })).await;
                            continue;
                        };
                        let out = match &job {
                            Job::Agent { .. } => acc.finish_agent(&hl, &rid, sig).await.map(Outcome::Account),
                            Job::User(_) => us.submit(&hl, &rid, sig).await.map(|_| Outcome::Done(tr!("Bestätigt und gesendet"))),
                        };
                        match &out {
                            Ok(_) => json_reply(&mut s, "200 OK", json!({ "ok": true, "message": tr!("Erledigt. Du kannst dieses Fenster schließen und zu LTX zurückkehren.") })).await,
                            Err(e) => json_reply(&mut s, "400 Bad Request", json!({ "error": e.to_string() })).await,
                        }
                        break out;
                    }
                    _ => respond(&mut s, "404 Not Found", "text/plain", "not found").await,
                }
            }
            _ => respond(&mut s, "404 Not Found", "text/plain", "not found").await,
        }
    };
    cancel_slot.lock().take();
    tracing::info!(ok = result.is_ok(), "Phantom-Brücke beendet");
    result
}
