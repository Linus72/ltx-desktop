use super::signing::*;
use crate::network::Network;
use alloy::primitives::{B256, U256};
use alloy::signers::local::PrivateKeySigner;
use serde_json::json;

const KEY: &str = "0x0123456789012345678901234567890123456789012345678901234567890123";

fn key() -> PrivateKeySigner {
    KEY.parse().unwrap()
}

fn u(h: &str) -> U256 {
    U256::from_str_radix(h.trim_start_matches("0x"), 16).unwrap()
}

fn check(sig: &Sig, r: &str, s: &str, v: u8) {
    assert_eq!(u(&sig.r), u(r), "r");
    assert_eq!(u(&sig.s), u(s), "s");
    assert_eq!(sig.v, v, "v");
}

fn v1() -> serde_json::Value {
    json!({"type":"order","orders":[{"a":1,"b":true,"p":"100","s":"100","r":false,"t":{"limit":{"tif":"Gtc"}}}],"grouping":"na"})
}

#[test]
fn key_address() {
    assert_eq!(format!("{:#x}", key().address()), "0x14791697260e4c9a71f18484c9f997b308e59325");
}

#[test]
fn v1_msgpack_hash_and_signatures() {
    let packed = rmp_serde::to_vec_named(&v1()).unwrap();
    assert_eq!(
        hex::encode(packed),
        "83a474797065a56f72646572a66f72646572739186a16101a162c3a170a3313030a173a3313030a172c2a17481a56c696d697481a3746966a3477463a867726f7570696e67a26e61"
    );
    let h = action_hash(&v1(), 0, None, None).unwrap();
    assert_eq!(format!("{h:#x}"), "0x884f2c32bb6dbdd65f6033e32fb28c0cb6f5b345db0f6471fd3366d85c9252c1");
    check(
        &sign_l1(&key(), Network::Mainnet, &v1(), 0, None, None).unwrap(),
        "0xd65369825a9df5d80099e513cce430311d7d26ddf477f5b3a33d2806b100d78e",
        "0x2b54116ff64054968aa237c20ca9ff68000f977c93289157748a3162b6ea940e",
        28,
    );
    check(
        &sign_l1(&key(), Network::Testnet, &v1(), 0, None, None).unwrap(),
        "0x82b2ba28e76b3d761093aaded1b1cdad4960b3af30212b343fb2e6cdfa4e3d54",
        "0x6b53878fc99d26047f4d7e8c90eb98955a109f44209163f52d8dc4278cbbd9f5",
        27,
    );
}

#[test]
fn v2_cloid() {
    let a = json!({"type":"order","orders":[{"a":1,"b":true,"p":"100","s":"100","r":false,"t":{"limit":{"tif":"Gtc"}},"c":"0x00000000000000000000000000000001"}],"grouping":"na"});
    check(
        &sign_l1(&key(), Network::Mainnet, &a, 0, None, None).unwrap(),
        "0x41ae18e8239a56cacbc5dad94d45d0b747e5da11ad564077fcac71277a946e3",
        "0x3c61f667e747404fe7eea8f90ab0e76cc12ce60270438b2058324681a00116da",
        27,
    );
    check(
        &sign_l1(&key(), Network::Testnet, &a, 0, None, None).unwrap(),
        "0xeba0664bed2676fc4e5a743bf89e5c7501aa6d870bdb9446e122c9466c5cd16d",
        "0x7f3e74825c9114bc59086f1eebea2928c190fdfbfde144827cb02b85bbe90988",
        28,
    );
}

#[test]
fn v3_trigger() {
    let a = json!({"type":"order","orders":[{"a":1,"b":true,"p":"100","s":"100","r":false,"t":{"trigger":{"isMarket":true,"triggerPx":"103","tpsl":"sl"}}}],"grouping":"na"});
    assert_eq!(
        hex::encode(rmp_serde::to_vec_named(&a).unwrap()),
        "83a474797065a56f72646572a66f72646572739186a16101a162c3a170a3313030a173a3313030a172c2a17481a77472696767657283a869734d61726b6574c3a9747269676765725078a3313033a47470736ca2736ca867726f7570696e67a26e61"
    );
    check(
        &sign_l1(&key(), Network::Mainnet, &a, 0, None, None).unwrap(),
        "0x98343f2b5ae8e26bb2587daad3863bc70d8792b09af1841b6fdd530a2065a3f9",
        "0x6b5bb6bb0633b710aa22b721dd9dee6d083646a5f8e581a20b545be6c1feb405",
        27,
    );
    check(
        &sign_l1(&key(), Network::Testnet, &a, 0, None, None).unwrap(),
        "0x971c554d917c44e0e1b6cc45d8f9404f32172a9d3b3566262347d0302896a2e4",
        "0x206257b104788f80450f8e786c329daa589aa0b32ba96948201ae556d5637eac",
        28,
    );
}

#[test]
fn v4_dummy_with_and_without_vault() {
    let a = json!({"type":"dummy","num":100000000000u64});
    assert_eq!(hex::encode(rmp_serde::to_vec_named(&a).unwrap()), "82a474797065a564756d6d79a36e756dcf000000174876e800");
    check(
        &sign_l1(&key(), Network::Mainnet, &a, 0, None, None).unwrap(),
        "0x53749d5b30552aeb2fca34b530185976545bb22d0b3ce6f62e31be961a59298",
        "0x755c40ba9bf05223521753995abb2f73ab3229be8ec921f350cb447e384d8ed8",
        27,
    );
    check(
        &sign_l1(&key(), Network::Testnet, &a, 0, None, None).unwrap(),
        "0x542af61ef1f429707e3c76c5293c80d01f74ef853e34b76efffcb57e574f9510",
        "0x17b8b32f086e8cdede991f1e2c529f5dd5297cbe8128500e00cbaf766204a613",
        28,
    );
    let vault = Some("0x1719884eb866cb12b2287399b15f7db5e7d775ea");
    check(
        &sign_l1(&key(), Network::Mainnet, &a, 0, vault, None).unwrap(),
        "0x3c548db75e479f8012acf3000ca3a6b05606bc2ec0c29c50c515066a326239",
        "0x4d402be7396ce74fbba3795769cda45aec00dc3125a984f2a9f23177b190da2c",
        28,
    );
    check(
        &sign_l1(&key(), Network::Testnet, &a, 0, vault, None).unwrap(),
        "0xe281d2fb5c6e25ca01601f878e4d69c965bb598b88fac58e475dd1f5e56c362b",
        "0x7ddad27e9a238d045c035bc606349d075d5c5cd00a6cd1da23ab5c39d4ef0f60",
        27,
    );
}

#[test]
fn v5_hash_only() {
    let a = json!({"type":"order","orders":[{"a":4,"b":true,"p":"1670.1","s":"0.0147","r":false,"t":{"limit":{"tif":"Ioc"}}}],"grouping":"na"});
    let h = action_hash(&a, 1677777606040, None, None).unwrap();
    assert_eq!(format!("{h:#x}"), "0x0fcbeda5ae3c4950a548021552a4fea2226858c4453571bf3f24ba017eac2908");
}

#[test]
fn v6_other_l1_actions() {
    let cases = [
        (
            json!({"type":"scheduleCancel"}),
            ("0x6cdfb286702f5917e76cd9b3b8bf678fcc49aec194c02a73e6d4f16891195df9", "0x6557ac307fa05d25b8d61f21fb8a938e703b3d9bf575f6717ba21ec61261b2a0", 27),
            ("0xc75bb195c3f6a4e06b7d395acc20bbb224f6d23ccff7c6a26d327304e6efaeed", "0x342f8ede109a29f2c0723bd5efb9e9100e3bbb493f8fb5164ee3d385908233df", 28),
        ),
        (
            json!({"type":"scheduleCancel","time":123456789}),
            ("0x609cb20c737945d070716dcc696ba030e9976fcf5edad87afa7d877493109d55", "0x16c685d63b5c7a04512d73f183b3d7a00da5406ff1f8aad33f8ae2163bab758b", 28),
            ("0x4e4f2dbd4107c69783e251b7e1057d9f2b9d11cee213441ccfa2be63516dc5bc", "0x706c656b23428c8ba356d68db207e11139ede1670481a9e01ae2dfcdb0e1a678", 27),
        ),
        (
            json!({"type":"createSubAccount","name":"example"}),
            ("0x51096fe3239421d16b671e192f574ae24ae14329099b6db28e479b86cdd6caa7", "0xb71f7d293af92d3772572afb8b102d167a7cef7473388286bc01f52a5c5b423", 27),
            ("0xa699e3ed5c2b89628c746d3298b5dc1cca604694c2c855da8bb8250ec8014a5b", "0x53f1b8153a301c72ecc655b1c315d64e1dcea3ee58921fd7507e35818fcc1584", 28),
        ),
        (
            json!({"type":"subAccountTransfer","subAccountUser":"0x1d9470d4b963f552e6f671a81619d395877bf409","isDeposit":true,"usd":10}),
            ("0x43592d7c6c7d816ece2e206f174be61249d651944932b13343f4d13f306ae602", "0x71a926cb5c9a7c01c3359ec4c4c34c16ff8107d610994d4de0e6430e5cc0f4c9", 28),
            ("0xe26574013395ad55ee2f4e0575310f003c5bb3351b5425482e2969fa51543927", "0xefb08999196366871f919fd0e138b3a7f30ee33e678df7cfaf203e25f0a4278", 28),
        ),
    ];
    for (a, main, test) in cases {
        check(&sign_l1(&key(), Network::Mainnet, &a, 0, None, None).unwrap(), main.0, main.1, main.2);
        check(&sign_l1(&key(), Network::Testnet, &a, 0, None, None).unwrap(), test.0, test.1, test.2);
    }
}

#[test]
fn v7_expires_after() {
    let h = action_hash(&v1(), 0, None, Some(1700000000000)).unwrap();
    assert_eq!(format!("{h:#x}"), "0xbfbb24419b62b190625a57b932968f8edc25d4e27ead21954202b8d6a7f6d5a3");
    check(
        &sign_l1(&key(), Network::Mainnet, &v1(), 0, None, Some(1700000000000)).unwrap(),
        "0xb508e3f051d08cbe967711165e57de575bc9ae1b0de24f0d60608120a56958af",
        "0x533289adbea6d4e7bd98c94181c4ded1811be7f42a31418fd331466556bd2b4e",
        28,
    );
}

#[test]
fn v8_rust_sdk_vector() {
    let k: PrivateKeySigner = "e908f86dbb4d55ac876378565aafeabc187f6690f046459397b17d9b9a19688e".parse().unwrap();
    let cid: B256 = "0xde6c4037798a4434ca03cd05f00e3b803126221375cd1e7eaaaf041768be06eb".parse().unwrap();
    let join = |s: Sig| format!("{}{}{:02x}", s.r, s.s.trim_start_matches("0x"), s.v);
    assert_eq!(
        join(sign_agent(&k, Network::Mainnet, cid).unwrap()),
        "0xfa8a41f6a3fa728206df80801a83bcbfbab08649cd34d9c0bfba7c7b2f99340f53a00226604567b98a1492803190d65a201d6805e5831b7044f17fd530aec7841c"
    );
    assert_eq!(
        join(sign_agent(&k, Network::Testnet, cid).unwrap()),
        "0x1713c0fc661b792a50e8ffdd59b637b1ed172d9a3aa4d801d9d88646710fb74b33959f4d075a7ccbec9f2374a6da21ffa4448d58d0413a0d335775f680a881431c"
    );
}

fn send_typed(primary: &str, time_field: &'static str) -> Typed {
    Typed {
        primary: primary.into(),
        fields: vec![
            ("hyperliquidChain", Field::Str("Testnet".into())),
            ("destination", Field::Str("0x5e9ee1089755c3435139848e47e6635505d5a13a".into())),
            ("amount", Field::Str("1".into())),
            (time_field, Field::U64(1687816341423)),
        ],
    }
}

#[test]
fn user_signed_usd_send_and_withdraw() {
    let t = send_typed("HyperliquidTransaction:UsdSend", "time");
    assert_eq!(format!("{:#x}", digest(&user_domain(0x66eee), &t)), "0xcacf7585cc49ca60c6c5fb3001e226c0ca03c46252c893eea574c78907b7cebe");
    check(
        &sign_user_local(&key(), 0x66eee, &t).unwrap(),
        "0x637b37dd731507cdd24f46532ca8ba6eec616952c56218baeff04144e4a77073",
        "0x11a6a24900e6e314136d2592e2f8d502cd89b7c15b198e1bee043c9589f9fad7",
        27,
    );
    let w = send_typed("HyperliquidTransaction:Withdraw", "time");
    check(
        &sign_user_local(&key(), 0x66eee, &w).unwrap(),
        "0x8363524c799e90ce9bc41022f7c39b4e9bdba786e5f9c72b20e43e1462c37cf9",
        "0x58b1411a775938b83e29182e8ef74975f9054c8e97ebf5ec2dc8d51bfc893881",
        28,
    );
}

#[test]
fn user_signed_approve_agent_and_wallet_sig_roundtrip() {
    let t = Typed {
        primary: "HyperliquidTransaction:ApproveAgent".into(),
        fields: vec![
            ("hyperliquidChain", Field::Str("Testnet".into())),
            ("agentAddress", Field::Addr("0x14791697260e4c9a71f18484c9f997b308e59325".parse().unwrap())),
            ("agentName", Field::Str(String::new())),
            ("nonce", Field::U64(1700000000000)),
        ],
    };
    let d = digest(&user_domain(0x66eee), &t);
    assert_eq!(format!("{d:#x}"), "0xbe4657030aabcd4c97e8bac3f5652f8cc6bfac3b6bff4acf8da7325ac1760ff0");
    let sig = sign_user_local(&key(), 0x66eee, &t).unwrap();
    check(
        &sig,
        "0x292f5d913a59746b2489b55edcebbc0dbb9a26d6170108025f8fcf778f7b159b",
        "0x31c424e4170dd7ee302c53422d452bc1df0b2b3e3161bdc51e9fabaeca333edc",
        27,
    );
    let hex65 = format!("{}{}{:02x}", sig.r, sig.s.trim_start_matches("0x"), sig.v);
    assert!(parse_wallet_sig(&hex65, &d, "0x14791697260e4c9a71f18484c9f997b308e59325").is_ok());
    assert!(parse_wallet_sig(&hex65, &d, "0x0000000000000000000000000000000000000001").is_err());
}

#[test]
fn nonce_counter_is_strictly_increasing() {
    let n = NonceGen::default();
    let a = n.next();
    let b = n.next();
    assert!(b > a);
}
