use crate::hl::wire::{dec, dec_opt};
use crate::market::universe::UniverseService;
use crate::types::{ActiveAssetView, DexMargin, Fill, FundingPayment, OpenOrder, Position, SpotBalance};
use rust_decimal::Decimal;
use serde_json::Value;

fn d(v: Option<&Value>) -> Decimal {
    v.and_then(dec).unwrap_or_default()
}

fn s(v: Option<&Value>) -> String {
    v.and_then(|x| x.as_str()).unwrap_or_default().to_string()
}

pub fn clearinghouse(dex: &str, v: &Value, uni: &UniverseService) -> (DexMargin, Vec<Position>) {
    let ms = v.get("marginSummary");
    let cms = v.get("crossMarginSummary");
    let margin = DexMargin {
        dex: dex.to_string(),
        account_value: d(ms.and_then(|m| m.get("accountValue"))),
        margin_used: d(ms.and_then(|m| m.get("totalMarginUsed"))),
        total_ntl: d(ms.and_then(|m| m.get("totalNtlPos"))),
        withdrawable: d(v.get("withdrawable")),
        maintenance: d(v.get("crossMaintenanceMarginUsed")),
        cross_account_value: d(cms.and_then(|m| m.get("accountValue"))),
    };
    let mut positions = Vec::new();
    for ap in v.get("assetPositions").and_then(|a| a.as_array()).into_iter().flatten() {
        let Some(p) = ap.get("position") else { continue };
        let coin = s(p.get("coin"));
        let szi = d(p.get("szi"));
        if szi.is_zero() {
            continue;
        }
        let lev = p.get("leverage");
        let market = uni.market_by_coin(&coin);
        let market_id = market.as_ref().map(|m| m.id.clone()).unwrap_or_else(|| format!("perp:{coin}"));
        let mark = uni.ctx(&market_id).and_then(|c| c.mark_px);
        positions.push(Position {
            market_id,
            dex: dex.to_string(),
            szi,
            size: szi.abs(),
            is_long: szi > Decimal::ZERO,
            entry_px: p.get("entryPx").and_then(dec_opt),
            mark_px: mark,
            position_value: d(p.get("positionValue")),
            unrealized_pnl: d(p.get("unrealizedPnl")),
            roe_pct: (d(p.get("returnOnEquity")) * Decimal::ONE_HUNDRED).round_dp(2),
            liq_px: p.get("liquidationPx").and_then(dec_opt).map(|x| match &market {
                Some(m) => crate::market::rounding::round_px_nearest(m, x),
                None => x.round_dp(6).normalize(),
            }),
            margin_used: d(p.get("marginUsed")),
            leverage: lev.and_then(|l| l.get("value")).and_then(|x| x.as_u64()).unwrap_or(1) as u32,
            is_cross: lev.and_then(|l| l.get("type")).and_then(|x| x.as_str()) == Some("cross"),
            max_leverage: p.get("maxLeverage").and_then(|x| x.as_u64()).map(|x| x as u32),
            funding_since_open: p.get("cumFunding").and_then(|c| c.get("sinceOpen")).and_then(dec_opt),
            tp: None,
            tp_pnl: None,
            sl_pnl: None,
            tps: vec![],
            sl: None,
            coin,
        });
    }
    (margin, positions)
}

pub fn open_order(o: &Value, uni: &UniverseService) -> Option<OpenOrder> {
    let coin = s(o.get("coin"));
    let sz = d(o.get("sz"));
    let orig = o.get("origSz").and_then(dec).unwrap_or(sz);
    let trigger_px = o.get("triggerPx").and_then(dec_opt).filter(|p| !p.is_zero());
    Some(OpenOrder {
        market_id: uni.market_by_coin(&coin).map(|m| m.id).unwrap_or_default(),
        oid: o.get("oid")?.as_u64()?,
        cloid: o.get("cloid").and_then(|c| c.as_str()).map(|c| c.to_string()),
        is_buy: o.get("side").and_then(|x| x.as_str()) == Some("B"),
        limit_px: d(o.get("limitPx")),
        sz,
        orig_sz: orig,
        filled_sz: (orig - sz).max(Decimal::ZERO).normalize(),
        timestamp: o.get("timestamp").and_then(|t| t.as_i64()).unwrap_or(0),
        order_type: o.get("orderType").and_then(|x| x.as_str()).unwrap_or("Limit").to_string(),
        tif: o.get("tif").and_then(|x| x.as_str()).map(|x| x.to_string()),
        reduce_only: o.get("reduceOnly").and_then(|x| x.as_bool()).unwrap_or(false),
        is_trigger: o.get("isTrigger").and_then(|x| x.as_bool()).unwrap_or(false),
        trigger_px,
        trigger_condition: s(o.get("triggerCondition")),
        is_position_tpsl: o.get("isPositionTpsl").and_then(|x| x.as_bool()).unwrap_or(false),
        coin,
    })
}

pub fn fill(f: &Value, uni: &UniverseService) -> Option<Fill> {
    let coin = s(f.get("coin"));
    let px = dec(f.get("px")?)?;
    let sz = dec(f.get("sz")?)?;
    Some(Fill {
        market_id: uni.market_by_coin(&coin).map(|m| m.id),
        px,
        sz,
        is_buy: f.get("side").and_then(|x| x.as_str()) == Some("B"),
        time: f.get("time")?.as_i64()?,
        dir: s(f.get("dir")),
        closed_pnl: d(f.get("closedPnl")),
        fee: d(f.get("fee")),
        fee_token: s(f.get("feeToken")),
        oid: f.get("oid").and_then(|x| x.as_u64()).unwrap_or(0),
        tid: f.get("tid").and_then(|x| x.as_u64()).unwrap_or(0),
        crossed: f.get("crossed").and_then(|x| x.as_bool()).unwrap_or(false),
        notional: (px * sz).round_dp(2),
        hash: s(f.get("hash")),
        start_position: d(f.get("startPosition")),
        liquidation: f.get("liquidation").map(|l| !l.is_null()).unwrap_or(false),
        coin,
    })
}

pub fn funding(f: &Value) -> Option<FundingPayment> {
    let inner = f.get("delta").unwrap_or(f);
    Some(FundingPayment {
        coin: s(inner.get("coin")),
        time: f.get("time")?.as_i64()?,
        usdc: d(inner.get("usdc")),
        szi: d(inner.get("szi")),
        rate: d(inner.get("fundingRate")),
    })
}

pub fn balances(v: &Value, uni: &UniverseService) -> Vec<SpotBalance> {
    let mut out = Vec::new();
    for b in v.get("balances").and_then(|b| b.as_array()).into_iter().flatten() {
        let coin = s(b.get("coin"));
        let total = d(b.get("total"));
        if total.is_zero() {
            continue;
        }
        let hold = d(b.get("hold"));
        let usd_value = token_usd(&coin, uni).map(|px| (px * total).round_dp(2));
        out.push(SpotBalance {
            token: b.get("token").and_then(|t| t.as_u64()).map(|t| t as u32),
            total,
            hold,
            available: (total - hold).max(Decimal::ZERO),
            entry_ntl: d(b.get("entryNtl")),
            usd_value,
            coin,
        });
    }
    out
}

pub fn token_usd(coin: &str, uni: &UniverseService) -> Option<Decimal> {
    if matches!(coin, "USDC" | "USDT0" | "USDH" | "USDE") {
        return Some(Decimal::ONE);
    }
    let st = uni.state.read();
    let m = st.stored.values().find(|s| {
        s.market.kind == crate::types::MarketKind::Spot && s.market.base == coin && s.market.quote == "USDC"
    })?;
    st.ctxs.get(&m.market.id).and_then(|c| c.mark_px.or(c.mid_px))
}

pub fn active_asset(v: &Value) -> Option<ActiveAssetView> {
    let pair = |k: &str| -> [Decimal; 2] {
        let a = v.get(k).and_then(|x| x.as_array());
        [d(a.and_then(|a| a.first())), d(a.and_then(|a| a.get(1)))]
    };
    let lev = v.get("leverage");
    Some(ActiveAssetView {
        coin: s(v.get("coin")),
        leverage: lev.and_then(|l| l.get("value")).and_then(|x| x.as_u64()).unwrap_or(1) as u32,
        is_cross: lev.and_then(|l| l.get("type")).and_then(|x| x.as_str()) == Some("cross"),
        max_trade_szs: pair("maxTradeSzs"),
        available: pair("availableToTrade"),
    })
}
