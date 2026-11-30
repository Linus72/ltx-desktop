use crate::error::{AppError, Result};
use crate::types::{Market, MarketKind, OrderDraft, OrderKind, OrderPreview, Position, RiskLimits};
use rust_decimal::Decimal;

#[derive(Debug, Clone)]
pub struct Check {
    pub is_buy: bool,
    pub px: Decimal,
    pub sz: Decimal,
    pub reduce_only: bool,
    pub is_trigger: bool,
    pub is_market: bool,
}

pub struct Context<'a> {
    pub limits: &'a RiskLimits,
    pub market: &'a Market,
    pub mark: Option<Decimal>,
    pub position: Option<&'a Position>,
    pub leverage: Option<u32>,
    pub closing: bool,
}

pub fn check(c: &Context, orders: &[Check]) -> Result<()> {
    let fail = |m: String| Err(AppError::Risk(m));
    if c.market.kind == MarketKind::Outcome {
        return fail("Outcome-Märkte sind nicht handelbar".into());
    }
    if c.market.delisted && orders.iter().any(|o| !o.reduce_only) {
        return fail("Markt ist delistet, nur reduzierende Orders erlaubt".into());
    }
    let opening: Decimal = orders.iter().filter(|o| !o.reduce_only).map(|o| o.px * o.sz).sum();
    if !c.closing && opening > c.limits.max_order_usd {
        return fail(format!(
            "Ordergröße {} USD über dem Limit von {} USD",
            opening.round_dp(2),
            c.limits.max_order_usd
        ));
    }
    if c.market.kind == MarketKind::Perp {
        if let Some(lev) = c.leverage {
            let cap = c.limits.max_leverage.min(c.market.max_leverage.unwrap_or(c.limits.max_leverage));
            if lev > cap && orders.iter().any(|o| !o.reduce_only) {
                return fail(format!("Hebel {lev}x über dem Limit von {cap}x"));
            }
        }
    }
    if let Some(mark) = c.mark.filter(|m| !m.is_zero()) {
        for o in orders.iter().filter(|o| !o.is_trigger) {
            let dev = ((o.px - mark) / mark * Decimal::ONE_HUNDRED).abs();
            let adverse = if o.is_buy { o.px > mark } else { o.px < mark };
            let limit = c.limits.max_price_deviation_pct;
            if adverse && dev > limit {
                return fail(format!(
                    "Preis weicht {}% vom Mark-Preis ab (Limit {limit}%)",
                    dev.round_dp(2)
                ));
            }
            if !adverse && !o.is_market && dev > limit * Decimal::TEN && !o.reduce_only {
                return fail(format!("Limitpreis {}% vom Mark entfernt, bitte prüfen", dev.round_dp(2)));
            }
        }
    }
    for o in orders.iter().filter(|o| o.reduce_only) {
        if c.market.kind == MarketKind::Spot {
            return fail("Reduce-only gibt es nur für Perps".into());
        }
        let Some(p) = c.position else {
            return fail("Reduce-only ohne offene Position".into());
        };
        if o.is_buy == p.is_long {
            return fail("Reduce-only-Order zeigt in Richtung der Position".into());
        }
        if !o.is_trigger && o.sz > p.size {
            return fail(format!("Reduce-only-Größe {} größer als die Position {}", o.sz, p.size));
        }
    }
    Ok(())
}

pub fn to_checks(d: &OrderDraft, p: &OrderPreview) -> Vec<Check> {
    let is_buy = d.side.is_buy();
    if d.kind == OrderKind::Scale {
        return p
            .legs
            .iter()
            .map(|l| Check { is_buy, px: l.px, sz: l.sz, reduce_only: d.reduce_only, is_trigger: false, is_market: false })
            .collect();
    }
    let (Some(sz), Some(px)) = (p.sz, p.px.or(p.trigger_px).or(p.est_px)) else { return vec![] };
    vec![Check {
        is_buy,
        px,
        sz,
        reduce_only: d.reduce_only,
        is_trigger: d.kind.is_trigger(),
        is_market: matches!(d.kind, OrderKind::Market | OrderKind::Twap),
    }]
}
