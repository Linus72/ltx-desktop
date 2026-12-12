use crate::db::Db;
use crate::hub::Hub;
use crate::journal::{self, stats};
use crate::network::Network;
use crate::trading::guard;
use crate::trading::rules::{self, DayStats, Intent, LastTrade};
use crate::types::*;
use chrono::{Local, TimeZone};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use std::sync::Arc;

fn perp(sz_decimals: u32) -> Market {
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

fn noon() -> i64 {
    let d = Local::now().date_naive().and_hms_opt(12, 0, 0).unwrap();
    Local.from_local_datetime(&d).earliest().unwrap().timestamp_millis()
}

fn earlier_today() -> (i64, i64) {
    let now = Local::now().timestamp_millis();
    let (start, _, _) = rules::day_bounds(now, 0);
    let span = (now - start).max(4);
    (start + span / 4, start + span / 2)
}

fn all_off() -> RiskRules {
    RiskRules { require_stop: false, tilt: false, ..RiskRules::default() }
}

fn long() -> Intent {
    Intent {
        perp: true,
        is_buy: true,
        entry: dec!(100),
        stop: Some(dec!(95)),
        size: dec!(1),
        leverage: Some(5),
        margin: Some(dec!(20)),
        free_margin: Some(dec!(1000)),
        ..Default::default()
    }
}

fn eval(r: &RiskRules, s: &DayStats, i: &Intent) -> Result<rules::Verdict, rules::Reject> {
    rules::evaluate(r, s, None, i, true, noon())
}

fn temp_db(name: &str) -> Arc<Db> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let p = std::env::temp_dir().join(format!("ltx-test-{name}-{nanos}.sqlite"));
    Arc::new(Db::open(&p).unwrap())
}

#[test]
fn size_is_risk_over_distance_rounded_down() {
    let m = perp(3);
    assert_eq!(rules::size_for_risk(&m, dec!(10), dec!(100), dec!(97)), Some(dec!(3.333)));
    assert_eq!(rules::size_for_risk(&m, dec!(10), dec!(97), dec!(100)), Some(dec!(3.333)));
    assert_eq!(rules::size_for_risk(&m, dec!(1), dec!(200), dec!(99)), Some(dec!(0.009)));
}

#[test]
fn size_rejects_zero_distance_and_tiny_risk() {
    let m = perp(0);
    assert_eq!(rules::size_for_risk(&m, dec!(10), dec!(100), dec!(100)), None);
    assert_eq!(rules::size_for_risk(&m, dec!(0), dec!(100), dec!(90)), None);
    assert_eq!(rules::size_for_risk(&m, dec!(5), dec!(100), dec!(90)), None);
}

#[test]
fn reduce_only_always_allowed_even_when_locked() {
    let r = RiskRules { daily_loss: true, ..RiskRules::default() };
    let lock = RiskLock { kind: "tageslimit".into(), reason: "x".into(), since: 0, until: noon() + 3_600_000 };
    let it = Intent { reduce_only: true, stop: None, ..long() };
    assert!(rules::evaluate(&r, &DayStats::default(), Some(&lock), &it, false, noon()).is_ok());
}

#[test]
fn lock_blocks_new_risk_until_expiry() {
    let r = all_off();
    let lock = RiskLock { kind: "tilt".into(), reason: "Tilt".into(), since: 0, until: noon() + 60_000 };
    let e = rules::evaluate(&r, &DayStats::default(), Some(&lock), &long(), true, noon()).unwrap_err();
    assert!(e.reason.contains("Gesperrt"));
    assert!(rules::evaluate(&r, &DayStats::default(), Some(&lock), &long(), true, noon() + 61_000).is_ok());
}

#[test]
fn stop_is_mandatory_and_twap_rejected() {
    let r = RiskRules { require_stop: true, ..all_off() };
    let no_stop = Intent { stop: None, ..long() };
    assert!(eval(&r, &DayStats::default(), &no_stop).unwrap_err().reason.contains("ohne Stop"));
    let twap = Intent { twap: true, ..long() };
    assert!(eval(&r, &DayStats::default(), &twap).unwrap_err().reason.contains("TWAP"));
    assert!(eval(&r, &DayStats::default(), &long()).is_ok());
    let spot = Intent { perp: false, stop: None, ..long() };
    assert!(eval(&r, &DayStats::default(), &spot).is_ok());
}

#[test]
fn stop_on_wrong_side_rejected() {
    let it = Intent { stop: Some(dec!(105)), ..long() };
    assert!(eval(&all_off(), &DayStats::default(), &it).unwrap_err().reason.contains("falschen Seite"));
}

#[test]
fn fixed_risk_caps_order_risk() {
    let r = RiskRules { fixed_risk: true, risk_usd: dec!(5), ..all_off() };
    assert!(eval(&r, &DayStats::default(), &long()).is_ok());
    let big = Intent { size: dec!(2), ..long() };
    assert!(eval(&r, &DayStats::default(), &big).unwrap_err().reason.contains("über dem festen Risiko"));
    let no_stop = Intent { stop: None, ..long() };
    assert!(eval(&r, &DayStats::default(), &no_stop).is_err());
}

#[test]
fn margin_must_suffice() {
    let it = Intent { margin: Some(dec!(50)), free_margin: Some(dec!(40)), ..long() };
    assert!(eval(&all_off(), &DayStats::default(), &it).unwrap_err().reason.contains("Margin"));
}

#[test]
fn max_leverage_rule() {
    let r = RiskRules { max_lev: true, max_leverage: 3, ..all_off() };
    assert!(eval(&r, &DayStats::default(), &long()).unwrap_err().reason.contains("Hebel"));
    let low = Intent { leverage: Some(3), ..long() };
    assert!(eval(&r, &DayStats::default(), &low).is_ok());
}

#[test]
fn daily_loss_counts_realized_plus_open_risk() {
    let r = RiskRules { daily_loss: true, daily_loss_in_r: true, daily_loss_limit: dec!(3), risk_usd: dec!(5), ..all_off() };
    let s = DayStats { realized_usd: dec!(-5), open_risk_usd: dec!(5), ..Default::default() };
    assert!(eval(&r, &s, &long()).is_ok());
    let big = Intent { size: dec!(2), ..long() };
    assert!(eval(&r, &s, &big).unwrap_err().reason.contains("Tageslimit"));
    let hit = DayStats { realized_usd: dec!(-15), ..Default::default() };
    assert!(eval(&r, &hit, &long()).unwrap_err().reason.contains("Tageslimit erreicht"));
    let usd = RiskRules { daily_loss_in_r: false, daily_loss_limit: dec!(12), ..r };
    assert!(eval(&usd, &s, &Intent { size: dec!(0.4), ..long() }).is_ok());
    assert!(eval(&usd, &s, &Intent { size: dec!(0.5), ..long() }).is_err());
}

#[test]
fn max_trades_per_day() {
    let r = RiskRules { max_trades: true, max_trades_per_day: 2, ..all_off() };
    let s = DayStats { trades_today: 2, ..Default::default() };
    assert!(eval(&r, &s, &long()).unwrap_err().reason.contains("Trades pro Tag"));
    let add = Intent { adds_to_position: true, ..long() };
    assert!(eval(&r, &s, &add).is_ok());
}

#[test]
fn loss_streak_pause() {
    let r = RiskRules { loss_streak: true, loss_streak_max: 3, loss_streak_pause_min: 30, ..all_off() };
    let last = LastTrade { closed_at: noon() - 10 * 60_000, pnl: dec!(-5), notional: dec!(100), risk: Some(dec!(5)), by_stop: true };
    let s = DayStats { loss_streak: 3, last: Some(last.clone()), ..Default::default() };
    assert!(eval(&r, &s, &long()).unwrap_err().reason.contains("Verluste in Folge"));
    let old = DayStats { loss_streak: 3, last: Some(LastTrade { closed_at: noon() - 31 * 60_000, ..last }), ..Default::default() };
    assert!(eval(&r, &old, &long()).is_ok());
}

#[test]
fn trading_hours() {
    let closed = RiskRules { hours: true, weekdays: vec![], ..all_off() };
    assert!(eval(&closed, &DayStats::default(), &long()).unwrap_err().reason.contains("Handelszeiten"));
    let open = RiskRules { hours: true, hours_start: "08:00".into(), hours_end: "20:00".into(), weekdays: (1..=7).collect(), ..all_off() };
    assert!(eval(&open, &DayStats::default(), &long()).is_ok());
    let late = RiskRules { hours_start: "13:00".into(), ..open };
    assert!(eval(&late, &DayStats::default(), &long()).is_err());
}

#[test]
fn tilt_warnings_and_pause() {
    let r = RiskRules { tilt: true, ..all_off() };
    let last = LastTrade { closed_at: noon() - 30_000, pnl: dec!(-5), notional: dec!(100), risk: Some(dec!(4)), by_stop: true };
    let s = DayStats { last: Some(last), ..Default::default() };
    let v = eval(&r, &s, &long()).unwrap();
    assert_eq!(v.tilt.len(), 2, "größer nach Verlust und Wiedereinstieg < 60 s: {:?}", v.tilt);
    let paused = RiskRules { tilt_pause: true, tilt_pause_min: 15, ..r };
    let e = eval(&paused, &s, &long()).unwrap_err();
    let l = e.lock.expect("Tilt-Pause setzt eine Sperre");
    assert_eq!(l.until, noon() + 15 * 60_000);
    assert!(rules::stop_moved_away(true, dec!(95), dec!(90)));
    assert!(!rules::stop_moved_away(true, dec!(95), dec!(97)));
    assert!(rules::stop_moved_away(false, dec!(105), dec!(110)));
}

#[test]
fn checklist_must_be_ticked() {
    let r = RiskRules { checklist_on: true, ..all_off() };
    let e = rules::evaluate(&r, &DayStats::default(), None, &long(), false, noon()).unwrap_err();
    assert!(e.reason.contains("Checkliste"));
    assert!(rules::evaluate(&r, &DayStats::default(), None, &long(), true, noon()).is_ok());
}

#[test]
fn lock_after_close_daily_until_next_trading_day() {
    let r = RiskRules { daily_loss: true, daily_loss_in_r: false, daily_loss_limit: dec!(10), ..all_off() };
    let s = DayStats { realized_usd: dec!(-10.5), ..Default::default() };
    let l = rules::lock_after_close(&r, &s, noon()).unwrap();
    let (_, end, _) = rules::day_bounds(noon(), 0);
    assert_eq!((l.kind.as_str(), l.until), ("tageslimit", end));
    assert!(rules::lock_after_close(&r, &DayStats { realized_usd: dec!(-9), ..Default::default() }, noon()).is_none());
    let st = RiskRules { loss_streak: true, loss_streak_max: 2, loss_streak_pause_min: 45, ..all_off() };
    let l = rules::lock_after_close(&st, &DayStats { loss_streak: 2, ..Default::default() }, noon()).unwrap();
    assert_eq!(l.until, noon() + 45 * 60_000);
}

#[test]
fn trading_day_respects_start_hour() {
    let (start, end, key) = rules::day_bounds(noon(), 0);
    assert!(start <= noon() && noon() < end);
    assert_eq!(key, Local::now().format("%Y-%m-%d").to_string());
    let (s13, _, _) = rules::day_bounds(noon(), 13);
    assert!(s13 < start);
}

#[test]
fn tightening_is_immediate_loosening_deferred() {
    let old = RiskRules { fixed_risk: true, risk_usd: dec!(10), daily_loss: true, daily_loss_limit: dec!(3), require_stop: true, ..RiskRules::default() };
    let tighter = RiskRules { risk_usd: dec!(5), daily_loss_limit: dec!(2), max_trades: true, ..old.clone() };
    assert!(!rules::is_loosening(&old, &tighter));
    let looser = RiskRules { risk_usd: dec!(20), ..old.clone() };
    assert!(rules::is_loosening(&old, &looser));
    assert_eq!(rules::stricter(&old, &looser).risk_usd, dec!(10));
    let off = RiskRules { require_stop: false, ..old.clone() };
    assert!(rules::is_loosening(&old, &off));
    assert!(rules::stricter(&old, &off).require_stop);
    let mixed = RiskRules { risk_usd: dec!(5), daily_loss_limit: dec!(9), ..old.clone() };
    let now = rules::stricter(&old, &mixed);
    assert_eq!((now.risk_usd, now.daily_loss_limit), (dec!(5), dec!(3)));
}

#[test]
fn values_of_disabled_rules_are_free() {
    let old = all_off();
    let changed = RiskRules { max_trades_per_day: 50, max_leverage: 40, loss_streak_max: 9, ..old.clone() };
    assert!(!rules::is_loosening(&old, &changed));
}

#[test]
fn checklist_and_unit_changes() {
    let old = RiskRules { checklist_on: true, daily_loss: true, ..all_off() };
    let added = RiskRules { checklist: [old.checklist.clone(), vec!["Neu".into()]].concat(), ..old.clone() };
    assert!(!rules::is_loosening(&old, &added));
    let removed = RiskRules { checklist: old.checklist[1..].to_vec(), ..old.clone() };
    assert!(rules::is_loosening(&old, &removed));
    let unit = RiskRules { daily_loss_in_r: !old.daily_loss_in_r, ..old.clone() };
    assert!(rules::is_loosening(&old, &unit));
    let later_day = RiskRules { day_start_hour: 6, ..old.clone() };
    assert!(rules::is_loosening(&old, &later_day));
}

#[test]
fn engine_defers_loosening_until_next_trading_day() {
    let db = temp_db("rules");
    let g = guard::for_test(db.clone(), Arc::new(Hub::default()));
    let on = RiskRules { fixed_risk: true, change_lock: true, ..g.rules() };
    let st = g.set_rules(on).unwrap();
    assert!(st.pending.is_none() && st.active.fixed_risk);
    let off = RiskRules { fixed_risk: false, ..g.rules() };
    let st = g.set_rules(off).unwrap();
    let p = st.pending.clone().expect("Lockerung vorgemerkt");
    assert!(st.active.fixed_risk, "gilt noch");
    assert!(p.effective_at > p.requested_at);
    let mut due = st;
    due.pending.as_mut().unwrap().effective_at = 1;
    db.set("risk_rules", &due).unwrap();
    let now = g.state();
    assert!(!now.active.fixed_risk && now.pending.is_none());
}

#[test]
fn rules_start_off_and_loosen_at_once_without_lock() {
    let d = RiskRules::default();
    assert!(!d.require_stop && !d.tilt && !d.fixed_risk && !d.daily_loss && !d.max_trades && !d.loss_streak && !d.checklist_on && !d.change_lock);
    assert!(eval(&d, &DayStats::default(), &Intent { stop: None, ..long() }).is_ok());
    let db = temp_db("nolock");
    let g = guard::for_test(db.clone(), Arc::new(Hub::default()));
    g.set_rules(RiskRules { require_stop: true, ..g.rules() }).unwrap();
    let st = g.set_rules(RiskRules { require_stop: false, ..g.rules() }).unwrap();
    assert!(st.pending.is_none() && !st.active.require_stop);
    g.set_rules(RiskRules { change_lock: true, ..g.rules() }).unwrap();
    let st = g.set_rules(RiskRules { change_lock: false, ..g.rules() }).unwrap();
    assert!(st.active.change_lock && st.pending.is_some());
}

fn fill(px: Decimal, sz: Decimal, is_buy: bool, start: Decimal, closed_pnl: Decimal, time: i64, tid: u64) -> Fill {
    Fill {
        market_id: Some("perp:BTC".into()),
        coin: "BTC".into(),
        px,
        sz,
        is_buy,
        time,
        dir: String::new(),
        closed_pnl,
        fee: dec!(0.05),
        fee_token: "USDC".into(),
        oid: tid,
        tid,
        crossed: true,
        notional: px * sz,
        hash: String::new(),
        start_position: start,
        liquidation: false,
    }
}

#[test]
fn closed_trade_has_correct_r_and_triggers_daily_lock() {
    let db = temp_db("journal");
    let hub = Arc::new(Hub::default());
    let j = journal::for_test(db.clone(), hub.clone());
    let net = Network::Testnet;
    let acc = "0x00000000000000000000000000000000000000aa";
    let (t0, t1) = earlier_today();
    j.set_intent(net, acc, "BTC", TradeIntent { stop: Some(dec!(95)), risk_usd: Some(dec!(5)), setup: Some("Breakout".into()), time: t0, ..Default::default() });
    let (mut o, mut c) = (vec![], vec![]);
    j.apply(net, acc, &fill(dec!(100), dec!(1), true, dec!(0), dec!(0), t0, 1), &[], &mut o, &mut c);
    assert_eq!((o.len(), c.len()), (1, 0));
    j.apply(net, acc, &fill(dec!(95), dec!(1), false, dec!(1), dec!(-5), t1, 2), &[], &mut o, &mut c);
    assert_eq!(c.len(), 1);
    let trades = journal::Journal::trades(&db, net, acc, 0, i64::MAX);
    let t = &trades[0];
    assert!(!t.open);
    assert_eq!(t.pnl_usd, Some(dec!(-5.10)));
    assert_eq!(t.r, Some(dec!(-1.02)));
    assert_eq!(t.setup.as_deref(), Some("Breakout"));
    assert_eq!(t.exit_px, Some(dec!(95)));

    let g = guard::for_test(db.clone(), hub);
    let r = RiskRules { daily_loss: true, daily_loss_in_r: true, daily_loss_limit: dec!(1), risk_usd: dec!(5), ..all_off() };
    db.set("risk_rules", &RulesState { active: r, pending: None }).unwrap();
    g.on_trade_closed(net, acc);
    let lock = g.lock(net, acc).expect("Tagessperre");
    assert_eq!(lock.kind, "tageslimit");
    let snap = AccountSnapshot::default();
    assert!(g.check_order(net, acc, &snap, &long()).is_err());
    assert!(g.check_order(net, acc, &snap, &Intent { reduce_only: true, ..long() }).is_ok());
}

#[test]
fn stats_win_rate_expectancy_drawdown() {
    let mk = |r: Decimal, at: i64| JournalTrade {
        pnl_usd: Some(r * dec!(10)),
        r: Some(r),
        open: false,
        opened_at: at - 1000,
        closed_at: Some(at),
        coin: "BTC".into(),
        ..Default::default()
    };
    let ts = vec![mk(dec!(2), 1), mk(dec!(-1), 2), mk(dec!(-1), 3), mk(dec!(3), 4)];
    let s = stats::compute(&ts, "gesamt", 0, 10);
    assert_eq!((s.count, s.wins, s.losses), (4, 2, 2));
    assert_eq!(s.win_rate, dec!(0.5));
    assert_eq!(s.expectancy_r, Some(dec!(0.75)));
    assert_eq!(s.avg_win_r, Some(dec!(2.5)));
    assert_eq!(s.avg_loss_r, Some(dec!(-1)));
    assert_eq!(s.max_dd_r, dec!(2));
    assert_eq!(s.equity.last().map(|e| e.r), Some(dec!(3)));
    assert_eq!(s.heat.len(), 84);
}

#[test]
fn overnight_hours_count_for_the_starting_weekday() {
    let at = |y: i32, m: u32, d: u32, h: u32| Local.from_local_datetime(&chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, 0, 0).unwrap()).earliest().unwrap().timestamp_millis();
    let r = RiskRules { hours: true, hours_start: "22:00".into(), hours_end: "06:00".into(), weekdays: vec![1, 2, 3, 4, 5], ..all_off() };
    assert!(rules::in_hours(&r, at(2026, 12, 18, 23)), "Freitag 23 Uhr");
    assert!(rules::in_hours(&r, at(2026, 12, 19, 2)), "Samstag 2 Uhr gehört zur Freitagnacht");
    assert!(!rules::in_hours(&r, at(2026, 12, 19, 23)), "Samstag 23 Uhr");
    assert!(!rules::in_hours(&r, at(2026, 12, 14, 2)), "Montag 2 Uhr gehört zur Sonntagnacht");
    assert!(rules::in_hours(&r, at(2026, 12, 15, 2)), "Dienstag 2 Uhr");
    assert!(!rules::in_hours(&r, at(2026, 12, 15, 12)), "Dienstag Mittag");
}
