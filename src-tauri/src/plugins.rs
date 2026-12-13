use crate::db::Db;
use crate::error::{AppError, Result};
use crate::types::{PluginInfo, PluginKind, PluginManifest, PluginPermission, PluginState};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub const SCHEME: &str = "ltxplugin";
pub const API: u32 = 1;
const KEY: &str = "plugins";
const MANIFEST: &str = "manifest.json";
const MAX_MANIFEST: u64 = 64 * 1024;

static SVC: OnceLock<Arc<Plugins>> = OnceLock::new();

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Grant {
    enabled: bool,
    approved: Vec<PluginPermission>,
}

#[derive(Deserialize)]
struct RawManifest {
    id: String,
    name: String,
    version: String,
    api: u32,
    #[serde(rename = "type")]
    kind: String,
    entry: String,
    #[serde(default)]
    permissions: Vec<String>,
}

pub struct Plugins {
    pub(crate) dir: PathBuf,
    db: Arc<Db>,
    pub(crate) pending: parking_lot::Mutex<HashMap<String, Pending>>,
}

pub(crate) struct Pending {
    pub src: PathBuf,
    pub manifest: PluginManifest,
    pub at: i64,
}

pub fn init(data_dir: &Path, db: Arc<Db>) -> Arc<Plugins> {
    SVC.get_or_init(|| {
        let dir = data_dir.join("plugins");
        if let Err(e) = std::fs::create_dir_all(&dir) {
            tracing::warn!(error = %e, "Plugin-Ordner nicht anlegbar");
        }
        Arc::new(Plugins::new(dir, db))
    })
    .clone()
}

pub fn get() -> Option<Arc<Plugins>> {
    SVC.get().cloned()
}

pub fn valid_id(id: &str) -> bool {
    let n = id.len();
    (2..=40).contains(&n)
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && id.bytes().next().map(|b| b.is_ascii_alphanumeric()).unwrap_or(false)
}

pub fn safe_rel(rel: &str) -> Option<PathBuf> {
    if rel.is_empty() || rel.len() > 200 || rel.contains('\\') || rel.contains('\0') || rel.starts_with('/') {
        return None;
    }
    let p = Path::new(rel);
    let ok = p.components().all(|c| match c {
        Component::Normal(s) => s.to_str().map(|s| !s.starts_with('.')).unwrap_or(false),
        _ => false,
    });
    ok.then(|| p.to_path_buf())
}

fn permission(p: &str) -> Option<PluginPermission> {
    Some(match p {
        "candles" => PluginPermission::Candles,
        "ticker" => PluginPermission::Ticker,
        "markets" => PluginPermission::Markets,
        "book" => PluginPermission::Book,
        _ => return None,
    })
}

pub fn parse_manifest(bytes: &[u8]) -> Result<PluginManifest> {
    let raw: RawManifest = serde_json::from_slice(bytes).map_err(|e| AppError::Invalid(crate::tr!("manifest.json ungültig: {}", e)))?;
    if !valid_id(&raw.id) {
        return Err(AppError::Invalid(crate::tr!("ID: 2 bis 40 Zeichen, nur a–z, 0–9 und Bindestrich")));
    }
    let name = raw.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 60 {
        return Err(AppError::Invalid(crate::tr!("Name: 1 bis 60 Zeichen")));
    }
    let version = raw.version.trim().to_string();
    if version.is_empty() || version.len() > 20 || !version.bytes().all(|b| b.is_ascii_alphanumeric() || b".+-".contains(&b)) {
        return Err(AppError::Invalid(crate::tr!("Version ungültig")));
    }
    if raw.api != API {
        return Err(AppError::Invalid(crate::tr!("API-Version {} wird nicht unterstützt, LTX kennt nur {}", raw.api, API)));
    }
    let kind = match raw.kind.as_str() {
        "indicator" => PluginKind::Indicator,
        "panel" => PluginKind::Panel,
        k => return Err(AppError::Invalid(crate::tr!("Unbekannter Typ „{}“, erlaubt sind indicator und panel", k))),
    };
    let entry_ok = safe_rel(&raw.entry).is_some() && (raw.entry.ends_with(".html") || raw.entry.ends_with(".htm"));
    if !entry_ok {
        return Err(AppError::Invalid(crate::tr!("entry muss eine HTML-Datei im Plugin-Ordner sein")));
    }
    let mut permissions = Vec::new();
    for p in &raw.permissions {
        let perm = permission(p).ok_or_else(|| AppError::Invalid(crate::tr!("Unbekanntes Recht „{}“, erlaubt sind candles, ticker, markets und book", p)))?;
        if permissions.contains(&perm) {
            return Err(AppError::Invalid(crate::tr!("Recht „{}“ doppelt", p)));
        }
        permissions.push(perm);
    }
    if kind == PluginKind::Panel && permissions.contains(&PluginPermission::Candles) {
        return Err(AppError::Invalid(crate::tr!("Kerzen bekommen in API 1 nur Plugins vom Typ indicator")));
    }
    permissions.sort();
    Ok(PluginManifest { id: raw.id, name, version, api: raw.api, kind, entry: raw.entry, permissions })
}

pub(crate) fn regular_file(p: &Path) -> Option<std::fs::Metadata> {
    let m = std::fs::symlink_metadata(p).ok()?;
    m.file_type().is_file().then_some(m)
}

pub(crate) fn read_manifest(dir: &Path) -> Result<PluginManifest> {
    let path = dir.join(MANIFEST);
    let meta = regular_file(&path).ok_or_else(|| AppError::Invalid(crate::tr!("manifest.json fehlt")))?;
    if meta.len() > MAX_MANIFEST {
        return Err(AppError::Invalid(crate::tr!("manifest.json ist zu groß")));
    }
    let bytes = std::fs::read(&path).map_err(|e| AppError::Invalid(crate::tr!("manifest.json nicht lesbar: {}", e)))?;
    let m = parse_manifest(&bytes)?;
    let entry = safe_rel(&m.entry).map(|r| dir.join(r));
    if entry.as_deref().and_then(regular_file).is_none() {
        return Err(AppError::Invalid(crate::tr!("Einstiegsdatei {} fehlt", m.entry)));
    }
    Ok(m)
}

fn covered(m: &PluginManifest, approved: &[PluginPermission]) -> bool {
    m.permissions.iter().all(|p| approved.contains(p))
}

impl Plugins {
    pub(crate) fn new(dir: PathBuf, db: Arc<Db>) -> Plugins {
        Plugins { dir, db, pending: parking_lot::Mutex::new(HashMap::new()) }
    }

    fn grants(&self) -> HashMap<String, Grant> {
        self.db.get(KEY).ok().flatten().unwrap_or_default()
    }

    fn save_grants(&self, g: &HashMap<String, Grant>) -> Result<()> {
        self.db.set(KEY, g)
    }

    pub(crate) fn set_grant(&self, id: &str, enabled: bool, approved: Vec<PluginPermission>) -> Result<()> {
        let mut g = self.grants();
        g.insert(id.to_string(), Grant { enabled, approved });
        self.save_grants(&g)
    }

    fn folder(&self, id: &str) -> Result<PathBuf> {
        if !valid_id(id) {
            return Err(AppError::Invalid(crate::tr!("Plugin-ID ungültig")));
        }
        Ok(self.dir.join(id))
    }

    pub fn state(&self) -> PluginState {
        let grants = self.grants();
        let mut plugins = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                let Ok(ft) = e.file_type() else { continue };
                let Some(folder) = e.file_name().to_str().map(str::to_string) else { continue };
                if !ft.is_dir() || folder.starts_with('.') {
                    continue;
                }
                let g = grants.get(&folder).cloned().unwrap_or_default();
                let res = read_manifest(&e.path()).and_then(|m| {
                    if m.id == folder {
                        Ok(m)
                    } else {
                        Err(AppError::Invalid(crate::tr!("Ordner „{}“ passt nicht zur ID „{}“", folder, m.id)))
                    }
                });
                let info = match res {
                    Ok(m) => {
                        let needs = !covered(&m, &g.approved);
                        let enabled = g.enabled && !needs;
                        PluginInfo {
                            url: enabled.then(|| format!("{SCHEME}://localhost/{}/{}", m.id, m.entry)),
                            folder,
                            enabled,
                            approved: g.approved,
                            needs_approval: needs,
                            error: None,
                            manifest: Some(m),
                        }
                    }
                    Err(err) => PluginInfo { folder, manifest: None, enabled: false, approved: g.approved, needs_approval: false, url: None, error: Some(err.to_string()) },
                };
                plugins.push(info);
            }
        }
        plugins.sort_by(|a, b| {
            let n = |p: &PluginInfo| p.manifest.as_ref().map(|m| m.name.to_lowercase()).unwrap_or_else(|| p.folder.clone());
            n(a).cmp(&n(b))
        });
        PluginState { dir: self.dir.display().to_string(), plugins }
    }

    pub fn active(&self, id: &str) -> Option<(PathBuf, PluginManifest)> {
        let dir = self.folder(id).ok()?;
        let m = read_manifest(&dir).ok()?;
        let g = self.grants().get(id).cloned()?;
        (m.id == id && g.enabled && covered(&m, &g.approved)).then_some((dir, m))
    }

    pub fn set_enabled(&self, id: &str, on: bool, approve: bool) -> Result<PluginState> {
        let m = read_manifest(&self.folder(id)?)?;
        if m.id != id {
            return Err(AppError::Invalid(crate::tr!("Ordnername passt nicht zur ID")));
        }
        let mut g = self.grants();
        let e = g.entry(id.to_string()).or_default();
        if approve {
            e.approved = m.permissions.clone();
        }
        if on && !covered(&m, &e.approved) {
            return Err(AppError::Invalid(crate::tr!("Erst die Rechte des Plugins bestätigen")));
        }
        e.enabled = on;
        self.save_grants(&g)?;
        tracing::info!(plugin = id, on, "Plugin geschaltet");
        Ok(self.state())
    }

    pub fn remove(&self, id: &str) -> Result<PluginState> {
        let dir = self.folder(id)?;
        let meta = std::fs::symlink_metadata(&dir).map_err(|_| AppError::Invalid(crate::tr!("Plugin nicht gefunden")))?;
        if !meta.file_type().is_dir() {
            return Err(AppError::Invalid(crate::tr!("Plugin nicht gefunden")));
        }
        std::fs::remove_dir_all(&dir).map_err(|e| AppError::Other(crate::tr!("Plugin nicht löschbar: {}", e)))?;
        let mut g = self.grants();
        g.remove(id);
        self.save_grants(&g)?;
        tracing::info!(plugin = id, "Plugin gelöscht");
        Ok(self.state())
    }
}

pub const CSP: &str = "default-src 'none'; script-src 'self' ltxplugin: 'unsafe-inline'; style-src 'self' ltxplugin: 'unsafe-inline'; img-src 'self' ltxplugin: data: blob:; font-src 'self' ltxplugin:; connect-src 'none'; media-src 'none'; object-src 'none'; frame-src 'none'; child-src 'none'; worker-src 'none'; manifest-src 'none'; form-action 'none'; base-uri 'none'; frame-ancestors tauri://localhost http://localhost:1420; sandbox allow-scripts";
const MAX_SERVE: u64 = 5 * 1024 * 1024;

fn mime(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        _ => return None,
    })
}

fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

impl Plugins {
    pub fn file(&self, path: &str) -> Option<(Vec<u8>, &'static str)> {
        let decoded = decode(path)?;
        let (id, rel) = decoded.trim_start_matches('/').split_once('/')?;
        let (dir, _) = self.active(id)?;
        let full = dir.join(safe_rel(rel)?);
        let meta = regular_file(&full)?;
        if meta.len() > MAX_SERVE {
            return None;
        }
        let root = dir.canonicalize().ok()?;
        if !full.canonicalize().ok()?.starts_with(&root) {
            return None;
        }
        let ct = mime(&full)?;
        Some((std::fs::read(&full).ok()?, ct))
    }
}

pub fn respond(req: &tauri::http::Request<Vec<u8>>) -> tauri::http::Response<Vec<u8>> {
    use tauri::http::{header, Method, Response, StatusCode};
    let found = (req.method() == Method::GET && req.uri().host() == Some("localhost") && crate::license::active())
        .then(|| get().and_then(|p| p.file(req.uri().path())))
        .flatten();
    let (status, body, ct) = match found {
        Some((body, ct)) => (StatusCode::OK, body, ct),
        None => (StatusCode::NOT_FOUND, crate::i18n::text("Nicht gefunden").as_bytes().to_vec(), "text/plain; charset=utf-8"),
    };
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, ct)
        .header(header::CONTENT_SECURITY_POLICY, CSP)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::REFERRER_POLICY, "no-referrer")
        .body(body)
        .unwrap_or_default()
}

const MAX_FILES: u32 = 200;
const MAX_BYTES: u64 = 20 * 1024 * 1024;
const MAX_DEPTH: usize = 8;
const PENDING_MS: i64 = 10 * 60_000;

fn walk(root: &Path, rel: &Path, depth: usize, out: &mut Vec<(PathBuf, u64)>, bytes: &mut u64) -> Result<()> {
    if depth > MAX_DEPTH {
        return Err(AppError::Invalid(crate::tr!("Ordner zu tief verschachtelt")));
    }
    let rd = std::fs::read_dir(root.join(rel)).map_err(|e| AppError::Invalid(crate::tr!("Ordner nicht lesbar: {}", e)))?;
    for e in rd {
        let e = e.map_err(|e| AppError::Invalid(e.to_string()))?;
        let name = e.file_name();
        let Some(n) = name.to_str() else { return Err(AppError::Invalid(crate::tr!("Dateiname ist kein gültiges UTF-8"))) };
        if n.starts_with('.') {
            continue;
        }
        let ft = e.file_type().map_err(|e| AppError::Invalid(e.to_string()))?;
        let r = rel.join(n);
        if ft.is_symlink() {
            return Err(AppError::Invalid(crate::tr!("Symbolischer Link {} ist nicht erlaubt", r.display())));
        } else if ft.is_dir() {
            walk(root, &r, depth + 1, out, bytes)?;
        } else if ft.is_file() {
            let len = e.metadata().map_err(|e| AppError::Invalid(e.to_string()))?.len();
            *bytes += len;
            out.push((r, len));
            if out.len() as u32 > MAX_FILES || *bytes > MAX_BYTES {
                return Err(AppError::Invalid(crate::tr!("Plugin zu groß: höchstens 200 Dateien und 20 MB")));
            }
        }
    }
    Ok(())
}

pub fn files(src: &Path) -> Result<Vec<(PathBuf, u64)>> {
    let mut out = Vec::new();
    let mut bytes = 0;
    walk(src, Path::new(""), 0, &mut out, &mut bytes)?;
    Ok(out)
}

impl Plugins {
    pub fn inspect(&self, src: PathBuf) -> Result<crate::types::PluginInspect> {
        let manifest = read_manifest(&src)?;
        let list = files(&src)?;
        let replaces = read_manifest(&self.dir.join(&manifest.id)).ok().map(|m| m.version);
        let now = crate::market::universe::now_ms();
        let mut seed = [0u8; 16];
        std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom").map_err(|e| AppError::Other(e.to_string()))?, &mut seed)
            .map_err(|e| AppError::Other(e.to_string()))?;
        let token = hex::encode(seed);
        let mut p = self.pending.lock();
        p.retain(|_, v| now - v.at < PENDING_MS);
        p.insert(token.clone(), Pending { src, manifest: manifest.clone(), at: now });
        Ok(crate::types::PluginInspect {
            token,
            files: list.len() as u32,
            bytes: list.iter().map(|(_, n)| n).sum(),
            manifest,
            replaces,
        })
    }

    pub fn install(&self, token: &str, confirmed: bool) -> Result<PluginState> {
        if !confirmed {
            return Err(AppError::Invalid(crate::tr!("Rechte zuerst bestätigen")));
        }
        let p = self.pending.lock().remove(token).ok_or_else(|| AppError::Invalid(crate::tr!("Auswahl abgelaufen, bitte den Ordner neu wählen")))?;
        if crate::market::universe::now_ms() - p.at >= PENDING_MS {
            return Err(AppError::Invalid(crate::tr!("Auswahl abgelaufen, bitte den Ordner neu wählen")));
        }
        let manifest = read_manifest(&p.src)?;
        if manifest != p.manifest {
            return Err(AppError::Invalid(crate::tr!("Das Plugin hat sich seit der Prüfung geändert")));
        }
        let list = files(&p.src)?;
        let id = manifest.id.clone();
        let tmp = self.dir.join(format!(".{id}.tmp"));
        let target = self.dir.join(&id);
        let io = |e: std::io::Error| AppError::Other(crate::tr!("Installation fehlgeschlagen: {}", e));
        if tmp.exists() {
            std::fs::remove_dir_all(&tmp).map_err(io)?;
        }
        std::fs::create_dir_all(&tmp).map_err(io)?;
        let copy = || -> std::io::Result<()> {
            for (rel, _) in &list {
                let to = tmp.join(rel);
                if let Some(parent) = to.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::copy(p.src.join(rel), &to)?;
            }
            Ok(())
        };
        if let Err(e) = copy().and_then(|_| read_manifest(&tmp).map(|_| ()).map_err(|e| std::io::Error::other(e.to_string()))) {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(io(e));
        }
        if std::fs::symlink_metadata(&target).is_ok() {
            std::fs::remove_dir_all(&target).map_err(io)?;
        }
        std::fs::rename(&tmp, &target).map_err(io)?;
        self.set_grant(&id, false, manifest.permissions.clone())?;
        tracing::info!(plugin = %id, version = %manifest.version, "Plugin installiert");
        Ok(self.state())
    }
}
