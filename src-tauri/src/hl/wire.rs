use base64::Engine;
use rust_decimal::Decimal;
use serde_json::Value;
use std::io::Read;
use std::str::FromStr;

pub fn dec(v: &Value) -> Option<Decimal> {
    match v {
        Value::String(s) => Decimal::from_str(s).or_else(|_| Decimal::from_scientific(s)).ok(),
        Value::Number(n) => Decimal::from_str(&n.to_string()).ok(),
        _ => None,
    }
}

pub fn dec_opt(v: &Value) -> Option<Decimal> {
    if v.is_null() {
        None
    } else {
        dec(v)
    }
}

pub fn inflate_b64(s: &str) -> Option<Value> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(s).ok()?;
    let mut out = Vec::with_capacity(bytes.len() * 4);
    flate2::read::DeflateDecoder::new(&bytes[..]).read_to_end(&mut out).ok()?;
    serde_json::from_slice(&out).ok()
}
