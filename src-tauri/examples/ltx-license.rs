use alloy::signers::local::PrivateKeySigner;
use ltx_lib::license::{self, License, PRODUCT};
use std::io::Read;

const ISSUER_SERVICE: &str = "com.ltx.terminal.license-issuer";
const DAY_MS: i64 = 86_400_000;

const USAGE: &str = "ltx-license keygen
ltx-license issue --name <Name> [--days <Tage> | --until <JJJJ-MM-TT>] [--id <ID>]
ltx-license verify <Lizenz>   (ohne Argument: von stdin)";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("keygen") => keygen(),
        Some("issue") => issue(&args[1..]),
        Some("verify") => verify(&args[1..]),
        _ => Err(USAGE.to_string()),
    };
    if let Err(e) = r {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(ISSUER_SERVICE, "issuer").map_err(|e| format!("Schlüsselbund: {e}"))
}

fn random(n: usize) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; n];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut buf)).map_err(|e| format!("Zufall nicht lesbar: {e}"))?;
    Ok(buf)
}

fn signer() -> Result<PrivateKeySigner, String> {
    let hex = entry()?.get_password().map_err(|_| "Kein Aussteller-Schlüssel im Schlüsselbund. Erst `ltx-license keygen`.".to_string())?;
    hex.parse::<PrivateKeySigner>().map_err(|_| "Aussteller-Schlüssel im Schlüsselbund ist beschädigt".to_string())
}

fn keygen() -> Result<(), String> {
    if let Ok(s) = signer() {
        return Err(format!("Aussteller-Schlüssel existiert bereits: {:#x}", s.address()));
    }
    let s = PrivateKeySigner::from_slice(&random(32)?).map_err(|e| e.to_string())?;
    entry()?.set_password(&hex::encode(s.to_bytes())).map_err(|e| format!("Schlüsselbund: {e}"))?;
    println!("{:#x}", s.address());
    eprintln!("Aussteller angelegt. Adresse in src-tauri/src/license.rs als ISSUER eintragen.");
    Ok(())
}

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

fn until_ms(date: &str) -> Result<i64, String> {
    let d: jiff::civil::Date = date.parse().map_err(|_| format!("Datum „{date}“ ungültig (JJJJ-MM-TT)"))?;
    let end = d.tomorrow().map_err(|e| e.to_string())?.to_datetime(jiff::civil::Time::midnight()).to_zoned_datetime(jiff::tz::TimeZone::UTC).map_err(|e| e.to_string())?;
    Ok(end.timestamp().as_millisecond())
}

fn issue(args: &[String]) -> Result<(), String> {
    let name = flag(args, "--name").filter(|n| !n.trim().is_empty()).ok_or("--name fehlt")?;
    let now = jiff::Timestamp::now().as_millisecond();
    let expires = match (flag(args, "--days"), flag(args, "--until")) {
        (Some(_), Some(_)) => return Err("Entweder --days oder --until".into()),
        (Some(d), None) => {
            let days: i64 = d.parse().ok().filter(|d| *d > 0).ok_or("--days muss eine positive Zahl sein")?;
            Some(now + days * DAY_MS)
        }
        (None, Some(u)) => Some(until_ms(u)?).filter(|e| *e > now).map(Some).ok_or("--until liegt in der Vergangenheit")?,
        (None, None) => None,
    };
    let id = match flag(args, "--id") {
        Some(id) => id.to_string(),
        None => hex::encode(random(6)?),
    };
    let s = signer()?;
    if s.address() != license::issuer() {
        eprintln!("Achtung: ISSUER in license.rs ({}) passt nicht zu diesem Schlüssel ({:#x}).", license::ISSUER, s.address());
    }
    let l = License { product: PRODUCT.into(), v: 1, id, name: name.trim().into(), issued: now, expires };
    let token = license::sign(&l, &s).map_err(|e| e.to_string())?;
    license::verify(&token, s.address()).map_err(|e| e.to_string())?;
    println!("{token}");
    Ok(())
}

fn verify(args: &[String]) -> Result<(), String> {
    let token = match args.first() {
        Some(t) => t.clone(),
        None => {
            let mut t = String::new();
            std::io::stdin().read_to_string(&mut t).map_err(|e| e.to_string())?;
            t
        }
    };
    let l = license::verify(&token, license::issuer()).map_err(|e| e.to_string())?;
    let state = license::state_at(Some(&l), jiff::Timestamp::now().as_millisecond());
    println!("{} | {} | ID {} | ausgestellt {} | gültig bis {} | {:?}", l.product, l.name, l.id, l.issued, l.expires.map(|e| e.to_string()).unwrap_or_else(|| "unbegrenzt".into()), state);
    Ok(())
}
