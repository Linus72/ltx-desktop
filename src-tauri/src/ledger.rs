use crate::tr;
use crate::error::{AppError, Result};
use crate::network::Network;
use alloy::dyn_abi::TypedData;
use alloy::primitives::hex;
use alloy::signers::ledger::coins_ledger::common::{APDUCommand, APDUData};
use alloy::signers::ledger::coins_ledger::errors::LedgerError as Transport;
use alloy::signers::ledger::coins_ledger::transports::native::NativeTransportError;
use alloy::signers::ledger::coins_ledger::transports::LedgerAsync;
use alloy::signers::ledger::coins_ledger::Ledger;
use alloy::signers::ledger::{HDPath, LedgerError, LedgerSigner};
use alloy::signers::Signer;
use futures_util::lock::Mutex;
use std::sync::Arc;

pub static LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub fn chain_id(net: Network) -> u64 {
    match net {
        Network::Mainnet => 42161,
        Network::Testnet => 421614,
    }
}

fn path_bytes(index: u32) -> Vec<u8> {
    const H: u32 = 0x8000_0000;
    let parts = [44 | H, 60 | H, index | H, 0, 0];
    let mut out = vec![parts.len() as u8];
    for p in parts {
        out.extend(p.to_be_bytes());
    }
    out
}

fn transport_text(e: &Transport) -> String {
    match e {
        Transport::BadRetcode(code) => status_text(*code as u16),
        Transport::UnknownAPDUCode(code) => status_text(*code),
        Transport::NativeTransportError(NativeTransportError::DeviceNotFound) => {
            tr!("Kein Ledger gefunden. Per USB anschließen, entsperren und die Ethereum-App öffnen.")
        }
        Transport::NativeTransportError(NativeTransportError::CantOpen(_)) => {
            tr!("Der Ledger ist belegt. Bitte Ledger Wallet (Ledger Live) schließen und erneut versuchen.")
        }
        other => format!("Ledger: {other}"),
    }
}

fn status_text(code: u16) -> String {
    match code {
        0x6985 => tr!("Auf dem Ledger abgelehnt."),
        0x6a80 => tr!("Der Ledger lehnt die Signatur ab. In der Ethereum-App unter Einstellungen „Blind signing“ einschalten und erneut versuchen."),
        0x5515 | 0x6804 | 0x6982 | 0x6b0c => tr!("Der Ledger ist gesperrt. Bitte entsperren und die Ethereum-App öffnen."),
        0x6d00 | 0x6e00 | 0x6e01 | 0x6511 | 0x6d02 => tr!("Bitte auf dem Ledger die Ethereum-App öffnen."),
        c => tr!("Ledger meldet Fehler {}. Ethereum-App öffnen und erneut versuchen.", format!("{c:#06x}")),
    }
}

fn ledger_text(e: &LedgerError) -> String {
    match e {
        LedgerError::LedgerError(t) => transport_text(t),
        LedgerError::UnsupportedAppVersion(v) => tr!("Bitte die Ethereum-App auf dem Ledger aktualisieren (mindestens {}).", v),
        other => format!("Ledger: {other}"),
    }
}

fn map_ledger(e: LedgerError) -> AppError {
    AppError::Signing(ledger_text(&e))
}

fn map_signer(e: alloy::signers::Error) -> AppError {
    use std::error::Error as _;
    if let alloy::signers::Error::Other(inner) = &e {
        if let Some(l) = inner.downcast_ref::<LedgerError>() {
            return AppError::Signing(ledger_text(l));
        }
    }
    let mut src = e.source();
    while let Some(s) = src {
        if let Some(l) = s.downcast_ref::<LedgerError>() {
            return AppError::Signing(ledger_text(l));
        }
        src = s.source();
    }
    AppError::Signing(format!("Ledger: {e}"))
}

pub async fn open(index: u32, confirm: bool) -> Result<LedgerSigner> {
    let ledger = Ledger::init().await.map_err(|e| AppError::Signing(transport_text(&e)))?;
    if confirm {
        let cmd = APDUCommand {
            cla: 0xe0,
            ins: 0x02,
            p1: 0x01,
            p2: 0x00,
            data: APDUData::new(&path_bytes(index)),
            response_len: None,
        };
        ledger.exchange(&cmd).await.map_err(|e| AppError::Signing(transport_text(&e)))?;
    }
    LedgerSigner::new_with_transport(HDPath::LedgerLive(index as usize), None, Arc::new(Mutex::new(ledger)))
        .await
        .map_err(map_ledger)
}

pub async fn sign_typed(signer: &LedgerSigner, typed_json: &str) -> Result<String> {
    let td: TypedData = serde_json::from_str(typed_json).map_err(|e| AppError::Signing(format!("Typed-Data: {e}")))?;
    let sig = signer.sign_dynamic_typed_data(&td).await.map_err(map_signer)?;
    Ok(format!("0x{}", hex::encode(sig.as_bytes())))
}

pub async fn deposit(signer: &LedgerSigner, rpc: &crate::arbitrum::Rpc, dep: &crate::types::DepositTx, units: u128) -> Result<String> {
    use alloy::consensus::{SignableTransaction, TxEip1559, TxEnvelope};
    use alloy::eips::eip2718::Encodable2718;
    use alloy::network::TxSigner;
    use alloy::primitives::{Bytes, TxKind, U256};
    use rust_decimal::Decimal;

    let from_addr = Signer::address(signer);
    let from = format!("{from_addr:#x}");
    let chain = rpc.chain_id().await?;
    if chain != dep.chain_id {
        return Err(AppError::Other(tr!("Arbitrum-RPC meldet Chain {}, erwartet {}", chain, dep.chain_id)));
    }
    let usdc = rpc.token_balance(&dep.to, &from).await?;
    if usdc < units {
        let have = Decimal::from(usdc.min(u64::MAX as u128) as u64) / Decimal::from(1_000_000u64);
        return Err(AppError::Invalid(tr!("Zu wenig USDC auf Arbitrum: {} USDC an {}", have.normalize(), from)));
    }
    let gas = rpc.estimate_gas(&from, &dep.to, &dep.data).await? * 12 / 10 + 5_000;
    let prio = rpc.priority_fee().await;
    let max_fee = rpc.base_fee().await? * 2 + prio;
    let cost = u128::from(gas) * max_fee;
    if rpc.eth_balance(&from).await? < cost {
        let eth = Decimal::from(cost.min(u64::MAX as u128) as u64) / Decimal::from(1_000_000_000_000_000_000u64);
        return Err(AppError::Invalid(tr!(
            "Zu wenig ETH auf Arbitrum für die Netzwerkgebühr (bis zu {} ETH). Bitte etwas ETH auf Arbitrum an {} senden.",
            eth.round_dp(6).normalize(),
            from
        )));
    }
    let to = dep.to.parse().map_err(|_| AppError::Other(tr!("USDC-Adresse ungültig")))?;
    let input = hex::decode(dep.data.trim_start_matches("0x")).map_err(|_| AppError::Other(tr!("Transaktionsdaten ungültig")))?;
    let mut tx = TxEip1559 {
        chain_id: chain,
        nonce: rpc.nonce(&from).await?,
        gas_limit: gas,
        max_fee_per_gas: max_fee,
        max_priority_fee_per_gas: prio,
        to: TxKind::Call(to),
        value: U256::ZERO,
        access_list: Default::default(),
        input: Bytes::from(input),
    };
    let sig = TxSigner::sign_transaction(signer, &mut tx).await.map_err(map_signer)?;
    let who = sig
        .recover_address_from_prehash(&tx.signature_hash())
        .map_err(|e| AppError::Signing(e.to_string()))?;
    if who != from_addr {
        return Err(AppError::Signing(tr!("Ledger-Signatur passt nicht zur Adresse")));
    }
    let env: TxEnvelope = tx.into_signed(sig).into();
    let hash = rpc.send_raw(&format!("0x{}", hex::encode(env.encoded_2718()))).await?;
    tracing::info!(%hash, %from, "Einzahlung über Arbitrum gesendet");
    for _ in 0..30 {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        match rpc.receipt_status(&hash).await? {
            Some(true) => return Ok(hash),
            Some(false) => return Err(AppError::Other(tr!("Einzahlung auf Arbitrum fehlgeschlagen (Tx {})", hash))),
            None => {}
        }
    }
    Ok(hash)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hl::signing::{self, Field, Typed};

    #[test]
    fn ledger_live_path() {
        let b = path_bytes(0);
        assert_eq!(b.len(), 21);
        assert_eq!(&b[..5], &[5, 0x80, 0, 0, 44]);
        assert_eq!(&path_bytes(3)[9..13], &(3u32 | 0x8000_0000).to_be_bytes());
    }

    #[test]
    fn typed_data_hash_matches_core_digest() {
        let addr: alloy::primitives::Address = "0x0d1d9635d0640821d15e323ac8adadfa9c111414".parse().unwrap();
        let typed = Typed {
            primary: "HyperliquidTransaction:ApproveAgent".into(),
            fields: vec![
                ("hyperliquidChain", Field::Str("Mainnet".into())),
                ("agentAddress", Field::Addr(addr)),
                ("agentName", Field::Str("LTX".into())),
                ("nonce", Field::U64(1_700_000_000_000)),
            ],
        };
        let domain = signing::user_domain(42161);
        let json = signing::typed_data_json(&domain, &typed).to_string();
        let td: TypedData = serde_json::from_str(&json).unwrap();
        assert_eq!(td.eip712_signing_hash().unwrap(), signing::digest(&domain, &typed));
    }
}
