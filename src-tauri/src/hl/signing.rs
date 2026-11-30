use crate::tr;
use crate::error::{AppError, Result};
use crate::network::Network;
use alloy::primitives::{keccak256, Address, B256, U256};
use alloy::signers::local::PrivateKeySigner;
use alloy::signers::SignerSync;
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, Serialize)]
pub struct Sig {
    pub r: String,
    pub s: String,
    pub v: u8,
}

#[derive(Default)]
pub struct NonceGen {
    last: AtomicU64,
}

impl NonceGen {
    pub fn next(&self) -> u64 {
        let now = crate::market::universe::now_ms() as u64;
        let mut cur = self.last.load(Ordering::Relaxed);
        loop {
            let n = (cur + 1).max(now);
            match self.last.compare_exchange_weak(cur, n, Ordering::SeqCst, Ordering::Relaxed) {
                Ok(_) => return n,
                Err(actual) => cur = actual,
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum Field {
    Str(String),
    Addr(Address),
    U64(u64),
    Bool(bool),
    B32(B256),
}

impl Field {
    fn sol_type(&self) -> &'static str {
        match self {
            Field::Str(_) => "string",
            Field::Addr(_) => "address",
            Field::U64(_) => "uint64",
            Field::Bool(_) => "bool",
            Field::B32(_) => "bytes32",
        }
    }
    fn encode(&self) -> B256 {
        match self {
            Field::Str(s) => keccak256(s.as_bytes()),
            Field::Addr(a) => B256::left_padding_from(a.as_slice()),
            Field::U64(n) => B256::from(U256::from(*n)),
            Field::Bool(b) => B256::from(U256::from(*b as u8)),
            Field::B32(b) => *b,
        }
    }
    fn json(&self) -> Value {
        match self {
            Field::Str(s) => json!(s),
            Field::Addr(a) => json!(format!("{a:#x}")),
            Field::U64(n) => json!(n),
            Field::Bool(b) => json!(b),
            Field::B32(b) => json!(format!("{b:#x}")),
        }
    }
}

pub struct Domain {
    pub name: &'static str,
    pub chain_id: u64,
}

pub struct Typed {
    pub primary: String,
    pub fields: Vec<(&'static str, Field)>,
}

impl Typed {
    fn type_string(&self) -> String {
        let inner: Vec<String> = self.fields.iter().map(|(n, f)| format!("{} {}", f.sol_type(), n)).collect();
        format!("{}({})", self.primary, inner.join(","))
    }
    pub fn struct_hash(&self) -> B256 {
        let mut buf = Vec::with_capacity(32 * (self.fields.len() + 1));
        buf.extend_from_slice(keccak256(self.type_string().as_bytes()).as_slice());
        for (_, f) in &self.fields {
            buf.extend_from_slice(f.encode().as_slice());
        }
        keccak256(buf)
    }
}

fn domain_separator(d: &Domain) -> B256 {
    let th = keccak256(b"EIP712Domain(string name,string version,uint256 chainId,address verifyingContract)");
    let mut buf = Vec::with_capacity(32 * 5);
    buf.extend_from_slice(th.as_slice());
    buf.extend_from_slice(keccak256(d.name.as_bytes()).as_slice());
    buf.extend_from_slice(keccak256(b"1").as_slice());
    buf.extend_from_slice(B256::from(U256::from(d.chain_id)).as_slice());
    buf.extend_from_slice(B256::ZERO.as_slice());
    keccak256(buf)
}

pub fn digest(d: &Domain, t: &Typed) -> B256 {
    let mut buf = Vec::with_capacity(66);
    buf.extend_from_slice(&[0x19, 0x01]);
    buf.extend_from_slice(domain_separator(d).as_slice());
    buf.extend_from_slice(t.struct_hash().as_slice());
    keccak256(buf)
}

pub fn typed_data_json(d: &Domain, t: &Typed) -> Value {
    let fields: Vec<Value> = t.fields.iter().map(|(n, f)| json!({ "name": n, "type": f.sol_type() })).collect();
    let mut message = serde_json::Map::new();
    for (n, f) in &t.fields {
        message.insert(n.to_string(), f.json());
    }
    json!({
        "types": {
            "EIP712Domain": [
                { "name": "name", "type": "string" },
                { "name": "version", "type": "string" },
                { "name": "chainId", "type": "uint256" },
                { "name": "verifyingContract", "type": "address" }
            ],
            t.primary.clone(): fields
        },
        "primaryType": t.primary,
        "domain": {
            "name": d.name,
            "version": "1",
            "chainId": d.chain_id,
            "verifyingContract": "0x0000000000000000000000000000000000000000"
        },
        "message": Value::Object(message)
    })
}

fn sign_digest(signer: &PrivateKeySigner, h: &B256) -> Result<Sig> {
    let sig = signer.sign_hash_sync(h).map_err(|e| AppError::Signing(e.to_string()))?;
    Ok(Sig { r: format!("{:#066x}", sig.r()), s: format!("{:#066x}", sig.s()), v: 27 + sig.v() as u8 })
}

pub fn action_hash(action: &Value, nonce: u64, vault: Option<&str>, expires_after: Option<u64>) -> Result<B256> {
    let mut data = rmp_serde::to_vec_named(action).map_err(|e| AppError::Signing(e.to_string()))?;
    data.extend_from_slice(&nonce.to_be_bytes());
    match vault {
        None => data.push(0x00),
        Some(v) => {
            data.push(0x01);
            let a: Address = v.parse().map_err(|_| AppError::Signing(tr!("Vault-Adresse ungültig")))?;
            data.extend_from_slice(a.as_slice());
        }
    }
    if let Some(e) = expires_after {
        data.push(0x00);
        data.extend_from_slice(&e.to_be_bytes());
    }
    Ok(keccak256(data))
}

pub fn sign_l1(
    signer: &PrivateKeySigner,
    net: Network,
    action: &Value,
    nonce: u64,
    vault: Option<&str>,
    expires_after: Option<u64>,
) -> Result<Sig> {
    let connection_id = action_hash(action, nonce, vault, expires_after)?;
    sign_agent(signer, net, connection_id)
}

pub fn sign_agent(signer: &PrivateKeySigner, net: Network, connection_id: B256) -> Result<Sig> {
    let agent = Typed {
        primary: "Agent".into(),
        fields: vec![
            ("source", Field::Str(if net.is_mainnet() { "a" } else { "b" }.into())),
            ("connectionId", Field::B32(connection_id)),
        ],
    };
    let d = digest(&Domain { name: "Exchange", chain_id: 1337 }, &agent);
    sign_digest(signer, &d)
}

pub fn hyperliquid_chain(net: Network) -> &'static str {
    if net.is_mainnet() {
        "Mainnet"
    } else {
        "Testnet"
    }
}

pub fn user_domain(chain_id: u64) -> Domain {
    Domain { name: "HyperliquidSignTransaction", chain_id }
}

pub fn parse_wallet_sig(hex_sig: &str, digest: &B256, expected: &str) -> Result<Sig> {
    let raw = hex::decode(hex_sig.trim().trim_start_matches("0x")).map_err(|_| AppError::Signing(tr!("Signatur ist kein Hex")))?;
    if raw.len() != 65 {
        return Err(AppError::Signing(tr!("Signatur muss 65 Byte lang sein")));
    }
    let mut v = raw[64];
    if v < 27 {
        v += 27;
    }
    let sig = alloy::primitives::Signature::from_bytes_and_parity(&raw[..64], v == 28);
    let who = sig
        .recover_address_from_prehash(digest)
        .map_err(|e| AppError::Signing(e.to_string()))?;
    let exp: Address = expected.parse().map_err(|_| AppError::Signing(tr!("Adresse ungültig")))?;
    if who != exp {
        return Err(AppError::Signing(tr!("Signatur stammt nicht von der verbundenen Wallet")));
    }
    Ok(Sig { r: format!("0x{}", hex::encode(&raw[..32])), s: format!("0x{}", hex::encode(&raw[32..64])), v })
}

#[allow(dead_code)]
pub fn sign_user_local(signer: &PrivateKeySigner, chain_id: u64, t: &Typed) -> Result<Sig> {
    sign_digest(signer, &digest(&user_domain(chain_id), t))
}
