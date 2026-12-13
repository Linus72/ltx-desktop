use crate::algo::pair::{excess_leg, same_asset, spot_for};
use crate::algo::run::{iceberg_clip, twap_slice};
use crate::db::Db;
use crate::plugins::{parse_manifest, safe_rel, valid_id, Plugins};
use crate::pro::materialize::materialize_due;
use crate::pro::plan;
use crate::pro::stealth::{link, rest_px, Link, RestPx};
use crate::remote::cmd::{flat_confirmed, word};
use crate::remote::{accept_chat, chunks, fresh};
use crate::report::corr::stats;
use crate::report::slippage;
use crate::screener::calc::{change, oi_change, Buf, Sample, FINE_MS, MINUTE_MS};
use crate::screener::hourly_rate;
use crate::types::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn market(sz_decimals: u32) -> Market {
    Market {
        id: "perp:BTC".into(),
        kind: MarketKind::Perp,
        coin: "BTC".into(),
        display: "BTC-USD".into(),
        base: "BTC".into(),
        quote: "USD".into(),
        dex: String::new(),
        asset_id: 0,
        sz_decimals,
        px_decimals: 6 - sz_decimals,
        max_leverage: Some(40),
        margin_tiers: vec![],
        margin_rule: MarginRule::Normal,
        delisted: false,
        categories: vec![],
        is_canonical: true,
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let p = std::env::temp_dir().join(format!("ltx-test-{name}-{nanos}"));
    std::fs::create_dir_all(&p).unwrap();
    p
}

// ------------------------------------------------------------ Stealth-Auslösung

#[test]
fn stealth_stop_fires_on_gap_through_stop() {
    assert!(plan::stop_hit(true, dec!(100), dec!(95)));
    assert!(plan::stop_hit(true, dec!(100), dec!(100)));
    assert!(!plan::stop_hit(true, dec!(100), dec!(100.01)));
    assert!(plan::stop_hit(false, dec!(100), dec!(108)));
    assert!(plan::stop_hit(false, dec!(100), dec!(100)));
    assert!(!plan::stop_hit(false, dec!(100), dec!(99.99)));
}

#[test]
fn stealth_target_fires_on_gap_through_target() {
    assert!(plan::target_hit(true, dec!(110), dec!(115)));
    assert!(!plan::target_hit(true, dec!(110), dec!(109.9)));
    assert!(plan::target_hit(false, dec!(90), dec!(85)));
    assert!(!plan::target_hit(false, dec!(90), dec!(90.1)));
}

#[test]
fn stealth_link_states_over_disconnect_and_reconnect() {
    assert_eq!(link(true, None, 1_000), Link::Up);
    assert_eq!(link(false, None, 1_000), Link::WentDown);
    assert_eq!(link(false, Some(1_000), 16_000), Link::Down(15_000));
    assert_eq!(link(true, Some(1_000), 61_000), Link::Back(60_000));
}

#[test]
fn stealth_rest_price_falls_back_between_mark_and_mid() {
    let both = RestPx { mark: Some(dec!(100)), mid: Some(dec!(101)) };
    assert_eq!(rest_px(both, TriggerSource::Mark), Some(dec!(100)));
    assert_eq!(rest_px(both, TriggerSource::Mid), Some(dec!(101)));
    assert_eq!(rest_px(both, TriggerSource::Last), Some(dec!(101)));
    let no_mark = RestPx { mark: None, mid: Some(dec!(101)) };
    assert_eq!(rest_px(no_mark, TriggerSource::Mark), Some(dec!(101)));
    let no_mid = RestPx { mark: Some(dec!(100)), mid: None };
    assert_eq!(rest_px(no_mid, TriggerSource::Mid), Some(dec!(100)));
    assert_eq!(rest_px(RestPx { mark: None, mid: None }, TriggerSource::Mark), None);
}

#[test]
fn stealth_ignores_rest_prices_from_an_earlier_outage() {
    use crate::pro::stealth::fresh;
    assert!(fresh(1_000, 4_000));
    assert!(fresh(1_000, 11_000));
    assert!(!fresh(1_000, 11_001));
    assert!(!fresh(0, 3_600_000));
}

// ---------------------------------------------------------------- Materialisieren

#[test]
fn materialize_only_after_configured_outage() {
    assert!(!materialize_due(30_000, 30));
    assert!(materialize_due(30_001, 30));
    assert!(!materialize_due(5_000, 30));
    assert!(materialize_due(1, 0));
}

// ------------------------------------------------------------------ Notfall-Stop

#[test]
fn emergency_stop_is_factor_times_stop_distance() {
    assert_eq!(plan::emergency_px(true, dec!(100), dec!(95), dec!(2)), Some(dec!(90)));
    assert_eq!(plan::emergency_px(false, dec!(100), dec!(105), dec!(2)), Some(dec!(110)));
    assert_eq!(plan::emergency_px(true, dec!(100), dec!(95), dec!(0.5)), Some(dec!(95)));
    assert_eq!(plan::emergency_px(true, dec!(10), dec!(1), dec!(2)), None);
    assert_eq!(plan::emergency_px(true, dec!(100), dec!(100), dec!(2)), None);
}

#[test]
fn emergency_stop_keeps_gap_to_liquidation() {
    assert!(plan::liq_gap_ok(true, dec!(90), Some(dec!(85)), dec!(100), dec!(1)));
    assert!(!plan::liq_gap_ok(true, dec!(90), Some(dec!(89.5)), dec!(100), dec!(1)));
    assert!(plan::liq_gap_ok(false, dec!(110), Some(dec!(115)), dec!(100), dec!(1)));
    assert!(!plan::liq_gap_ok(false, dec!(110), Some(dec!(110.5)), dec!(100), dec!(1)));
    assert!(plan::liq_gap_ok(true, dec!(90), None, dec!(100), dec!(1)));
    assert_eq!(plan::liq_gap_pct(true, dec!(90), Some(dec!(85)), dec!(100)), Some(dec!(5)));
}

#[test]
fn emergency_stop_moves_only_in_steps_from_breakeven() {
    assert_eq!(plan::emergency_step(true, dec!(100), dec!(100), dec!(90), dec!(5), dec!(5)), Some(dec!(95)));
    assert_eq!(plan::emergency_step(true, dec!(100), dec!(99), dec!(90), dec!(5), dec!(5)), None);
    assert_eq!(plan::emergency_step(true, dec!(100), dec!(100), dec!(94), dec!(5), dec!(5)), None);
    assert_eq!(plan::emergency_step(false, dec!(100), dec!(100), dec!(110), dec!(5), dec!(5)), Some(dec!(105)));
    assert_eq!(plan::emergency_step(true, dec!(100), dec!(100), dec!(90), dec!(5), Decimal::ZERO), None);
}

// ------------------------------------------------------- Automationen nur enger

#[test]
fn automations_only_tighten_stops() {
    assert_eq!(plan::tighten(true, dec!(95), dec!(97)), Some(dec!(97)));
    assert_eq!(plan::tighten(true, dec!(95), dec!(94)), None);
    assert_eq!(plan::tighten(true, dec!(95), dec!(95)), None);
    assert_eq!(plan::tighten(false, dec!(105), dec!(103)), Some(dec!(103)));
    assert_eq!(plan::tighten(false, dec!(105), dec!(106)), None);
}

#[test]
fn trailing_stop_never_loosens_when_price_falls_back() {
    let best = plan::better(true, None, dec!(110));
    let stop = plan::tighten(true, dec!(95), plan::trail_from(true, best, dec!(5))).unwrap();
    assert_eq!(stop, dec!(105));
    let best = plan::better(true, Some(best), dec!(104));
    assert_eq!(best, dec!(110));
    assert_eq!(plan::tighten(true, stop, plan::trail_from(true, best, dec!(5))), None);
    let best = plan::better(false, Some(dec!(90)), dec!(95));
    assert_eq!(best, dec!(90));
}

#[test]
fn breakeven_includes_fee_buffer() {
    assert_eq!(plan::breakeven_px(true, dec!(100), dec!(10)), dec!(100.1));
    assert_eq!(plan::breakeven_px(false, dec!(100), dec!(10)), dec!(99.9));
}

// ----------------------------------------------------------------------- Slicing

#[test]
fn twap_slices_split_rest_evenly_and_finish_with_rest() {
    let m = market(3);
    assert_eq!(twap_slice(&m, dec!(1), 4, Decimal::ONE, Decimal::ZERO), dec!(0.25));
    assert_eq!(twap_slice(&m, dec!(0.75), 3, Decimal::ONE, Decimal::ZERO), dec!(0.25));
    assert_eq!(twap_slice(&m, dec!(0.25), 1, Decimal::ONE, Decimal::ZERO), dec!(0.25));
    assert_eq!(twap_slice(&m, dec!(1), 2, dec!(2.5), Decimal::ZERO), dec!(1));
    assert_eq!(twap_slice(&m, dec!(0.001), 4, Decimal::ONE, Decimal::ZERO), dec!(0.001));
    assert_eq!(twap_slice(&m, dec!(0.0015), 2, Decimal::ONE, Decimal::ZERO), dec!(0.0015));
}

#[test]
fn twap_slices_respect_lot_size() {
    let m = market(2);
    let sz = twap_slice(&m, dec!(1), 3, Decimal::ONE, Decimal::ZERO);
    assert_eq!(sz, dec!(0.33));
    assert_eq!(sz.scale(), 2);
}

#[test]
fn iceberg_clips_show_visible_size_and_absorb_dust() {
    let m = market(3);
    assert_eq!(iceberg_clip(&m, dec!(1), dec!(0.3), Decimal::ONE, Decimal::ZERO), dec!(0.3));
    assert_eq!(iceberg_clip(&m, dec!(0.35), dec!(0.3), Decimal::ONE, Decimal::ZERO), dec!(0.3));
    assert_eq!(iceberg_clip(&m, dec!(0.3005), dec!(0.3), Decimal::ONE, Decimal::ZERO), dec!(0.3005));
    assert_eq!(iceberg_clip(&m, dec!(0.2), dec!(0.3), Decimal::ONE, Decimal::ZERO), dec!(0.2));
}

#[test]
fn slices_never_leave_a_rest_below_the_minimum_order_value() {
    use crate::algo::run::min_size;
    let m = market(3);
    let min = min_size(&m, dec!(100));
    assert_eq!(min, dec!(0.105));
    assert_eq!(twap_slice(&m, dec!(1), 20, Decimal::ONE, min), dec!(0.105));
    assert_eq!(twap_slice(&m, dec!(0.3), 2, Decimal::ONE, min), dec!(0.15));
    assert_eq!(twap_slice(&m, dec!(0.2), 2, Decimal::ONE, min), dec!(0.2));
    assert_eq!(twap_slice(&m, dec!(0.25), 2, Decimal::ONE, min), dec!(0.125));
    assert_eq!(iceberg_clip(&m, dec!(0.35), dec!(0.3), Decimal::ONE, min), dec!(0.35));
    assert_eq!(iceberg_clip(&m, dec!(1), dec!(0.05), Decimal::ONE, min), dec!(0.105));
    assert_eq!(min_size(&m, Decimal::ZERO), Decimal::ZERO);
}

// ----------------------------------------------------------------- Pair-Ausgleich

#[test]
fn pair_reduces_the_overfilled_leg() {
    let (ma, mb) = (market(3), market(3));
    assert_eq!(excess_leg(&ma, &mb, dec!(1), dec!(1), dec!(1), dec!(2)), Some((true, dec!(0.5))));
    assert_eq!(excess_leg(&ma, &mb, dec!(0.5), dec!(2), dec!(1), dec!(2)), Some((false, dec!(1))));
}

#[test]
fn pair_accepts_fills_within_tolerance() {
    let (ma, mb) = (market(3), market(3));
    assert_eq!(excess_leg(&ma, &mb, dec!(1), dec!(1.99), dec!(1), dec!(2)), None);
    assert_eq!(excess_leg(&ma, &mb, dec!(1), dec!(2), dec!(1), dec!(2)), None);
    assert_eq!(excess_leg(&ma, &mb, dec!(1), dec!(1), Decimal::ZERO, dec!(2)), None);
}

fn spot(coin: &str, base: &str, quote: &str, canonical: bool, asset_id: u32) -> Market {
    Market {
        id: format!("spot:{coin}"),
        kind: MarketKind::Spot,
        coin: coin.into(),
        display: format!("{base}/{quote}"),
        base: base.into(),
        quote: quote.into(),
        asset_id,
        is_canonical: canonical,
        ..market(2)
    }
}

#[test]
fn carry_finds_spot_pair_for_perp() {
    let mut perp = market(2);
    perp.coin = "HYPE".into();
    let list = [spot("@107", "HYPE", "USDC", false, 10_107), spot("@9", "HYPE", "USDT", false, 10_009), spot("PURR/USDC", "PURR", "USDC", true, 10_000)];
    assert_eq!(spot_for(&perp, list.iter()).map(|s| s.coin), Some("@107".into()));
    let twin = [spot("@300", "HYPE", "USDC", false, 10_300), spot("@200", "HYPE", "USDC", false, 10_200)];
    assert_eq!(spot_for(&perp, twin.iter()).map(|s| s.coin), Some("@200".into()));
    let mut gone = spot("@107", "HYPE", "USDC", false, 10_107);
    gone.delisted = true;
    assert!(spot_for(&perp, [gone].iter()).is_none());
    let mut hip3 = perp.clone();
    hip3.dex = "xyz".into();
    assert!(spot_for(&hip3, list.iter()).is_none());
}

#[test]
fn carry_rejects_same_name_with_other_price() {
    assert!(same_asset(Some(dec!(58.83)), Some(dec!(58.85))));
    assert!(same_asset(Some(dec!(100)), Some(dec!(95))));
    assert!(!same_asset(Some(dec!(100)), Some(dec!(94.9))));
    assert!(!same_asset(Some(dec!(0.75)), Some(dec!(0.000685))));
    assert!(!same_asset(Some(dec!(48.3)), Some(dec!(100.75))));
    assert!(!same_asset(None, Some(dec!(1))));
    assert!(!same_asset(Some(dec!(1)), Some(Decimal::ZERO)));
}

// ----------------------------------------------------------------- Screener-Fenster

fn ramp(minutes: i64) -> (Buf, i64) {
    let mut b = Buf::default();
    let n = minutes * 6;
    for i in 0..=n {
        b.push(Sample { t: i * FINE_MS, px: Decimal::from(1000 + i) / dec!(10), vlm: None, oi: Some(Decimal::from(10_000 + i)) });
    }
    (b, n * FINE_MS)
}

#[test]
fn screener_short_window_uses_fine_buffer() {
    let (b, now) = ramp(60);
    assert_eq!(change(&b, dec!(136), now, 5 * MINUTE_MS), Some(dec!(2.26)));
}

#[test]
fn screener_long_window_uses_minute_buffer() {
    let (b, now) = ramp(60);
    assert_eq!(change(&b, dec!(136), now, 60 * MINUTE_MS), Some(dec!(36)));
    assert_eq!(oi_change(&b, dec!(10360), now), Some(dec!(3.6)));
}

#[test]
fn screener_window_without_data_stays_empty() {
    let (b, now) = ramp(3);
    assert_eq!(change(&b, dec!(118), now, 5 * MINUTE_MS), None);
    let mut gap = Buf::default();
    gap.push(Sample { t: 0, px: dec!(100), vlm: None, oi: None });
    gap.push(Sample { t: 10 * MINUTE_MS, px: dec!(110), vlm: None, oi: None });
    assert_eq!(change(&gap, dec!(110), 10 * MINUTE_MS, 5 * MINUTE_MS), None);
}

#[test]
fn predicted_funding_is_normalised_to_hours() {
    let hl = serde_json::json!({"fundingRate": "0.0000125", "nextFundingTime": 1, "fundingIntervalHours": 1});
    assert_eq!(hourly_rate(&hl), Some(dec!(0.0000125)));
    let four = serde_json::json!({"fundingRate": "0.00005", "fundingIntervalHours": 4});
    assert_eq!(hourly_rate(&four), Some(dec!(0.0000125)));
    let bare = serde_json::json!({"fundingRate": "-0.0001"});
    assert_eq!(hourly_rate(&bare), Some(dec!(-0.0001)));
    assert_eq!(hourly_rate(&serde_json::json!({})), None);
}

// ---------------------------------------------------------------------- Slippage

#[test]
fn slippage_is_positive_when_worse() {
    assert_eq!(slippage(true, dec!(101), dec!(100), dec!(2)), (dec!(100), dec!(2)));
    assert_eq!(slippage(false, dec!(99), dec!(100), dec!(2)), (dec!(100), dec!(2)));
    assert_eq!(slippage(true, dec!(99.5), dec!(100), dec!(1)), (dec!(-50), dec!(-0.5)));
    assert_eq!(slippage(false, dec!(100.25), dec!(100), dec!(4)), (dec!(-25), dec!(-1)));
}

// ----------------------------------------------------------- Korrelation und Beta

fn series(n: i64, f: impl Fn(i64) -> Decimal) -> HashMap<i64, Decimal> {
    (0..n).map(|i| (i * 3_600_000, f(i))).collect()
}

fn wave(i: i64) -> Decimal {
    Decimal::from((i * 7) % 11 - 5) / dec!(1000)
}

#[test]
fn correlation_and_beta_of_scaled_series() {
    let b = series(40, wave);
    let a2 = series(40, |i| wave(i) * dec!(2));
    let p = stats(&a2, &b);
    assert_eq!(p.corr, Some(dec!(1)));
    assert_eq!(p.beta, Some(dec!(2)));
    let neg = series(40, |i| -wave(i));
    let q = stats(&neg, &b);
    assert_eq!(q.corr, Some(dec!(-1)));
    assert_eq!(q.beta, Some(dec!(-1)));
}

#[test]
fn correlation_needs_enough_overlapping_points() {
    let b = series(29, wave);
    let p = stats(&b, &b);
    assert_eq!(p.corr, None);
    assert_eq!(p.beta, None);
    let shifted: HashMap<i64, Decimal> = series(40, wave).into_iter().map(|(t, v)| (t + 1, v)).collect();
    assert_eq!(stats(&shifted, &series(40, wave)).corr, None);
    let flat = series(40, |_| dec!(0.001));
    assert_eq!(stats(&series(40, wave), &flat).beta, None);
}

// ---------------------------------------------------------------------- Telegram

#[test]
fn telegram_parses_command_word() {
    assert_eq!(word("/flat ok"), "/flat");
    assert_eq!(word("/Status@LtxBot"), "/status");
    assert_eq!(word("  /hilfe  "), "/hilfe");
    assert_eq!(word(""), "");
    assert_eq!(word("hallo /status"), "hallo");
}

#[test]
fn telegram_accepts_only_the_allowed_chat() {
    assert!(accept_chat(Some(42), 42));
    assert!(!accept_chat(Some(42), 43));
    assert!(!accept_chat(Some(42), -42));
    assert!(!accept_chat(None, 42));
}

#[test]
fn telegram_ignores_stale_messages() {
    let now = 1_800_000_000_000;
    assert!(fresh(now / 1000 - 120, now));
    assert!(!fresh(now / 1000 - 121, now));
    assert!(fresh(now / 1000, now));
}

#[test]
fn telegram_flat_needs_confirmation_within_60_seconds() {
    assert!(flat_confirmed(Some(1_000), 61_000));
    assert!(!flat_confirmed(Some(1_000), 61_001));
    assert!(!flat_confirmed(None, 1_000));
    assert!(!flat_confirmed(Some(5_000), 1_000));
}

#[test]
fn telegram_splits_long_messages() {
    let line = "x".repeat(100);
    let text = vec![line.as_str(); 90].join("\n");
    let parts = chunks(&text);
    assert!(parts.len() >= 3);
    assert!(parts.iter().all(|p| p.chars().count() <= 4000));
    assert_eq!(parts.join("\n"), text);
    let long = chunks(&"y".repeat(5000));
    assert_eq!(long.len(), 1);
    assert_eq!(long[0].chars().count(), 4000);
    assert!(chunks("   ").is_empty());
}

// ----------------------------------------------------------------- Plugin-Rechte

const MANIFEST: &str = r#"{"id":"demo","name":"Demo","version":"1.0.0","api":1,"type":"indicator","entry":"index.html","permissions":["ticker","candles"]}"#;

fn manifest_with(field: &str, value: &str) -> String {
    let mut v: serde_json::Value = serde_json::from_str(MANIFEST).unwrap();
    v[field] = serde_json::from_str(value).unwrap();
    v.to_string()
}

#[test]
fn plugin_manifest_accepts_known_permissions() {
    let m = parse_manifest(MANIFEST.as_bytes()).unwrap();
    assert_eq!(m.id, "demo");
    assert_eq!(m.kind, PluginKind::Indicator);
    assert_eq!(m.permissions, vec![PluginPermission::Candles, PluginPermission::Ticker]);
}

#[test]
fn plugin_manifest_rejects_other_permissions_and_fields() {
    for (field, value) in [
        ("permissions", r#"["candles","trade"]"#),
        ("permissions", r#"["book","book"]"#),
        ("api", "2"),
        ("type", r#""widget""#),
        ("entry", r#""../index.html""#),
        ("entry", r#""/index.html""#),
        ("entry", r#""main.js""#),
        ("entry", r#"".hidden/index.html""#),
        ("id", r#""Bad_ID""#),
        ("id", r#""x""#),
        ("name", r#""""#),
        ("version", r#""1 0""#),
    ] {
        assert!(parse_manifest(manifest_with(field, value).as_bytes()).is_err(), "{field} = {value}");
    }
    let panel = manifest_with("type", r#""panel""#);
    assert!(parse_manifest(panel.as_bytes()).is_err());
    assert!(parse_manifest(b"kein json").is_err());
}

#[test]
fn plugin_paths_stay_inside_the_folder() {
    assert_eq!(safe_rel("a/b.js"), Some(PathBuf::from("a/b.js")));
    for bad in ["", "../a", "a/../b", ".hidden/x", "a/.env", "a\\b", "/etc/passwd", "./a"] {
        assert_eq!(safe_rel(bad), None, "{bad}");
    }
    assert!(valid_id("sma-cross"));
    assert!(valid_id("a1"));
    assert!(!valid_id("-abc"));
    assert!(!valid_id("abc_def"));
    assert!(!valid_id(&"a".repeat(41)));
}

fn write_plugin(dir: &Path, manifest: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("manifest.json"), manifest).unwrap();
    std::fs::write(dir.join("index.html"), "<!doctype html><title>x</title>").unwrap();
    std::fs::write(dir.join("data.bin"), [0u8, 1, 2]).unwrap();
}

fn plugins_env(name: &str) -> (PathBuf, Plugins) {
    let root = temp_dir(name);
    let dir = root.join("plugins");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(root.join("secret.txt"), "geheim").unwrap();
    let db = Arc::new(Db::open(&root.join("ltx.sqlite")).unwrap());
    (root, Plugins::new(dir, db))
}

#[test]
fn plugin_starts_off_and_needs_approval() {
    let (_root, p) = plugins_env("plugin-off");
    write_plugin(&p.dir.join("demo"), MANIFEST);
    let s = p.state();
    assert_eq!(s.plugins.len(), 1);
    let info = &s.plugins[0];
    assert!(!info.enabled);
    assert!(info.needs_approval);
    assert!(info.url.is_none());
    assert!(p.file("/demo/index.html").is_none());
    assert!(p.set_enabled("demo", true, false).is_err());
    let s = p.set_enabled("demo", true, true).unwrap();
    assert!(s.plugins[0].enabled);
    assert_eq!(s.plugins[0].url.as_deref(), Some("ltxplugin://localhost/demo/index.html"));
}

#[test]
fn plugin_files_are_served_only_from_its_folder() {
    let (_root, p) = plugins_env("plugin-serve");
    write_plugin(&p.dir.join("demo"), MANIFEST);
    p.set_enabled("demo", true, true).unwrap();
    let (body, ct) = p.file("/demo/index.html").unwrap();
    assert!(ct.starts_with("text/html"));
    assert!(!body.is_empty());
    assert!(p.file("/demo/../secret.txt").is_none());
    assert!(p.file("/demo/%2e%2e/secret.txt").is_none());
    assert!(p.file("/demo/..%2fsecret.txt").is_none());
    assert!(p.file("/demo/data.bin").is_none());
    assert!(p.file("/demo/manifest.json").is_some());
    assert!(p.file("/other/index.html").is_none());
    p.set_enabled("demo", false, false).unwrap();
    assert!(p.file("/demo/index.html").is_none());
}

#[test]
fn plugin_with_new_permission_is_switched_off() {
    let (_root, p) = plugins_env("plugin-perm");
    let dir = p.dir.join("demo");
    write_plugin(&dir, MANIFEST);
    p.set_enabled("demo", true, true).unwrap();
    std::fs::write(dir.join("manifest.json"), manifest_with("permissions", r#"["candles","ticker","book"]"#)).unwrap();
    let s = p.state();
    assert!(!s.plugins[0].enabled);
    assert!(s.plugins[0].needs_approval);
    assert!(p.file("/demo/index.html").is_none());
    assert!(p.set_enabled("demo", true, false).is_err());
    assert!(p.set_enabled("demo", true, true).unwrap().plugins[0].enabled);
}

#[test]
fn plugin_folder_must_match_id() {
    let (_root, p) = plugins_env("plugin-folder");
    write_plugin(&p.dir.join("andere"), MANIFEST);
    let s = p.state();
    assert!(s.plugins[0].error.is_some());
    assert!(p.set_enabled("andere", true, true).is_err());
}

#[test]
fn plugin_install_requires_confirmation_and_stays_off() {
    let (root, p) = plugins_env("plugin-install");
    let src = root.join("quelle");
    write_plugin(&src, MANIFEST);
    std::fs::write(src.join(".DS_Store"), "x").unwrap();
    let ins = p.inspect(src.clone()).unwrap();
    assert_eq!(ins.manifest.id, "demo");
    assert_eq!(ins.files, 3);
    assert!(ins.replaces.is_none());
    assert!(p.install(&ins.token, false).is_err());
    let s = p.install(&ins.token, true).unwrap();
    assert!(!s.plugins[0].enabled);
    assert!(!s.plugins[0].needs_approval);
    assert!(!p.dir.join("demo/.DS_Store").exists());
    assert!(p.install(&ins.token, true).is_err());
    let again = p.inspect(src).unwrap();
    assert_eq!(again.replaces.as_deref(), Some("1.0.0"));
}

#[test]
fn plugin_install_rejects_symlinks() {
    let (root, p) = plugins_env("plugin-link");
    let src = root.join("quelle");
    write_plugin(&src, MANIFEST);
    std::os::unix::fs::symlink(root.join("secret.txt"), src.join("link.txt")).unwrap();
    assert!(p.inspect(src).is_err());
}

#[test]
fn plugin_install_detects_changes_after_inspect() {
    let (root, p) = plugins_env("plugin-change");
    let src = root.join("quelle");
    write_plugin(&src, MANIFEST);
    let ins = p.inspect(src.clone()).unwrap();
    std::fs::write(src.join("manifest.json"), manifest_with("permissions", r#"["candles","ticker","book"]"#)).unwrap();
    assert!(p.install(&ins.token, true).is_err());
}

// ------------------------------------------------------------- Live, nur lesend

#[tokio::test]
#[ignore]
async fn live_outcome_expiry_format() {
    use crate::hl::outcomes::{expiry, questions_by_outcome};
    use crate::network::Network;
    let _ = rustls::crypto::ring::default_provider().install_default();
    for net in [Network::Testnet, Network::Mainnet] {
        let hl = crate::hl::Hyperliquid::new(net);
        let meta = hl.info.info("outcomeMeta").await.expect("outcomeMeta");
        let questions = questions_by_outcome(&meta);
        let list = meta.get("outcomes").and_then(|o| o.as_array()).cloned().unwrap_or_default();
        let mut with = 0usize;
        let mut without = Vec::new();
        for o in &list {
            let id = o.get("outcome").and_then(|v| v.as_u64());
            let q = id.and_then(|i| questions.get(&i));
            match expiry(o, q) {
                Some(t) => {
                    with += 1;
                    assert!((1_700_000_000_000..2_100_000_000_000).contains(&t), "Fälligkeit unplausibel: {t}");
                }
                None => without.push(o.get("description").and_then(|d| d.as_str()).unwrap_or("").chars().take(120).collect::<String>()),
            }
        }
        println!("{}: Outcomes {} | mit Fälligkeit {with} | ohne {}", net.as_str(), list.len(), without.len());
        for d in without.iter().take(5) {
            println!("  ohne Fälligkeit: {d}");
        }
    }
}

#[tokio::test]
#[ignore]
async fn live_carry_pairs() {
    use crate::exchange::Exchange;
    use crate::network::Network;
    let _ = rustls::crypto::ring::default_provider().install_default();
    for net in [Network::Testnet, Network::Mainnet] {
        let u = crate::hl::Hyperliquid::new(net).load_universe().await.expect("Universum");
        let pairs: Vec<String> = u
            .markets
            .iter()
            .filter_map(|p| spot_for(p, u.markets.iter()).map(|s| (p.coin.clone(), s.coin)))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|(p, s)| format!("{p} {s}"))
            .collect();
        let mids = crate::hl::Hyperliquid::new(net).info.info("allMids").await.expect("allMids");
        let px = |c: &str| mids.get(c).and_then(|v| v.as_str()).and_then(|v| v.parse::<Decimal>().ok());
        let same: Vec<&String> = pairs.iter().filter(|x| x.split_once(' ').map(|(p, s)| same_asset(px(p), px(s))).unwrap_or(false)).collect();
        println!("{}: Carry-Paare {} {:?}", net.as_str(), pairs.len(), pairs);
        println!("  mit gleichem Preis {}: {same:?}", same.len());
        if net == Network::Mainnet {
            assert!(same.iter().any(|p| p.starts_with("HYPE ")), "HYPE fehlt");
        }
    }
}

// ------------------------------------------------------------------------- Lizenz

fn test_issuer() -> alloy::signers::local::PrivateKeySigner {
    alloy::signers::local::PrivateKeySigner::from_slice(&[7u8; 32]).unwrap()
}

fn lic(expires: Option<i64>) -> crate::license::License {
    crate::license::License { product: crate::license::PRODUCT.into(), v: 1, id: "a1b2c3".into(), name: "Test".into(), issued: 1_000, expires }
}

#[test]
fn license_signed_by_issuer_is_valid() {
    use crate::license::{sign, verify};
    let s = test_issuer();
    let token = sign(&lic(None), &s).unwrap();
    assert_eq!(verify(&token, s.address()).unwrap(), lic(None));
    let wrapped: String = token.chars().enumerate().flat_map(|(i, c)| if i % 40 == 39 { vec![c, '\n', ' '] } else { vec![c] }).collect();
    assert_eq!(verify(&wrapped, s.address()).unwrap().id, "a1b2c3");
}

#[test]
fn license_rejects_other_issuer_and_tampering() {
    use crate::license::{sign, verify};
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    let s = test_issuer();
    let other = alloy::signers::local::PrivateKeySigner::from_slice(&[9u8; 32]).unwrap();
    let token = sign(&lic(None), &other).unwrap();
    assert!(verify(&token, s.address()).is_err());
    assert!(verify(&sign(&lic(None), &s).unwrap(), alloy::primitives::Address::ZERO).is_err());
    let good = sign(&lic(Some(2_000)), &s).unwrap();
    let (head, sig) = good.rsplit_once('.').unwrap();
    let payload = String::from_utf8(URL_SAFE_NO_PAD.decode(head.trim_start_matches("LTXPRO1.")).unwrap()).unwrap();
    let forged = payload.replace("\"expires\":2000", "\"expires\":null");
    assert_ne!(forged, payload);
    assert!(verify(&format!("LTXPRO1.{}.{sig}", URL_SAFE_NO_PAD.encode(forged)), s.address()).is_err());
    assert!(verify(&good.replacen("LTXPRO1.", "LTXPRO2.", 1), s.address()).is_err());
    assert!(verify("kein schlüssel", s.address()).is_err());
}

#[test]
fn license_payload_must_be_well_formed() {
    use crate::license::{sign, verify};
    let s = test_issuer();
    let mut wrong = lic(None);
    wrong.product = "Anderes".into();
    assert!(verify(&sign(&wrong, &s).unwrap(), s.address()).is_err());
    let mut v2 = lic(None);
    v2.v = 2;
    assert!(verify(&sign(&v2, &s).unwrap(), s.address()).is_err());
    assert!(verify(&sign(&lic(Some(1_000)), &s).unwrap(), s.address()).is_err());
    let mut nameless = lic(None);
    nameless.name = " ".into();
    assert!(verify(&sign(&nameless, &s).unwrap(), s.address()).is_err());
}

#[test]
fn license_expires_at_its_end() {
    use crate::license::state_at;
    assert_eq!(state_at(None, 5), LicenseState::None);
    assert_eq!(state_at(Some(&lic(None)), i64::MAX), LicenseState::Valid);
    assert_eq!(state_at(Some(&lic(Some(2_000))), 1_999), LicenseState::Valid);
    assert_eq!(state_at(Some(&lic(Some(2_000))), 2_000), LicenseState::Expired);
}

#[test]
fn license_issuer_is_configured() {
    assert_ne!(crate::license::issuer(), alloy::primitives::Address::ZERO);
}

#[test]
fn license_gates_pro_commands_but_never_safety() {
    use crate::license::gated;
    let handlers = include_str!("lib.rs");
    for cmd in ["algo_submit", "screener_open", "pair_open", "carry_quote", "calendar_import", "tax_export", "telegram_set_token", "plugin_install", "market_hours", "outcomes"] {
        assert!(gated(cmd), "{cmd}");
    }
    for cmd in ["pro_materialize", "pro_state", "algo_pause", "algo_cancel", "algo_state", "pair_close", "screener_close", "telegram_delete_token", "plugin_remove", "plugin_state", "app_unlock", "app_lock_now", "license_install", "license_status", "place_order", "close_position", "kill_switch"] {
        assert!(!gated(cmd), "{cmd}");
        assert!(handlers.contains(&format!("commands::{cmd},")), "{cmd} fehlt im Handler");
    }
    let src = include_str!("license.rs");
    let list = src.split("const GATED").nth(1).unwrap().split("];").next().unwrap();
    for name in list.split('"').skip(1).step_by(2) {
        assert!(handlers.contains(&format!("commands::{name},")), "{name} ist kein Befehl");
    }
}

fn plain_draft() -> OrderDraft {
    serde_json::from_value(serde_json::json!({
        "marketId": "perp:BTC", "side": "buy", "kind": "market", "px": null, "triggerPx": null, "size": "0.01",
        "sizePct": null, "tp": null, "sl": "90000", "scale": null, "twap": null
    }))
    .unwrap()
}

#[test]
fn license_needed_only_for_pro_order_fields() {
    use crate::license::uses_pro;
    let d = plain_draft();
    assert!(!uses_pro(&d));
    let mut s = d.clone();
    s.stop_mode = Some(StopMode::Stealth);
    assert!(uses_pro(&s));
    let mut e = d.clone();
    e.stop_mode = Some(StopMode::Exchange);
    assert!(!uses_pro(&e));
    let mut a = d.clone();
    a.auto = Some(Automation::default());
    assert!(uses_pro(&a));
    let mut t = d.clone();
    t.targets = Some(vec![]);
    assert!(!uses_pro(&t));
    t.targets = Some(vec![DraftTarget { px: dec!(110000), pct: dec!(50) }]);
    assert!(uses_pro(&t));
    assert!(crate::license::check_draft(&d).is_ok());
}

// ---------------------------------------------------------------------- Kalender

#[test]
fn calendar_ics_ignores_alarms_and_unknown_zones() {
    let root = temp_dir("ics");
    let db = Db::open(&root.join("ltx.sqlite")).unwrap();
    let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART;TZID=Europe/Berlin:20261218T143000\r\nSUMMARY:EZB Zinsentscheid\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nSUMMARY:Alarm notification\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART;TZID=W. Europe Standard Time:20261219T143000\r\nSUMMARY:Outlook-Termin\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:20261220T120000Z\r\nSUMMARY:CPI\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let res = crate::calendar::import_ics(&db, ics, &[]);
    assert_eq!(res.added, 2, "{:?}", res.errors);
    assert_eq!(res.errors.len(), 1);
    assert!(res.errors[0].starts_with("Outlook-Termin"));
    let list = crate::calendar::list(&db);
    let ezb = list.iter().find(|e| e.title == "EZB Zinsentscheid").expect("Titel aus VEVENT");
    assert_eq!(ezb.time, 1_797_600_600_000);
    assert!(list.iter().all(|e| e.title != "Alarm notification"));
}
