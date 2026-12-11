use crate::tr;
use crate::error::{AppError, Result};
use crate::pro::plan;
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
    /// Stealth: Notfall-Stop an der Börse zum lokalen Stop.
    pub emergency: Option<Emergency>,
}

/// Prüfdaten des Notfall-Stops (Stealth-Modus).
#[derive(Debug, Clone)]
pub struct Emergency {
    pub is_long: bool,
    pub entry: Decimal,
    pub local_stop: Decimal,
    pub px: Decimal,
    pub size: Decimal,
    pub liq: Option<Decimal>,
    pub liq_gap_pct: Decimal,
    pub max_r: Decimal,
    /// 1 R in USD.
    pub one_r: Decimal,
}

impl Emergency {
    pub fn loss_usd(&self) -> Decimal {
        plan::loss_at(self.is_long, self.entry, self.px, self.size).round_dp(2)
    }

    pub fn r(&self) -> Option<Decimal> {
        (self.one_r > Decimal::ZERO).then(|| (self.loss_usd() / self.one_r).round_dp(2))
    }
}

/// Notfall-Stop prüfen: Seite, Abstand zur Liquidation, Verlust in R.
pub fn check_emergency(e: &Emergency) -> Result<()> {
    let fail = |m: String| Err(AppError::Risk(m));
    let beyond = if e.is_long { e.px < e.local_stop } else { e.px > e.local_stop };
    if !beyond {
        return fail("Notfall-Stop muss hinter dem lokalen Stop liegen".into());
    }
    if !plan::liq_gap_ok(e.is_long, e.px, e.liq, e.entry, e.liq_gap_pct) {
        return fail(format!(
            "Notfall-Stop {} liegt zu nah am Liquidationspreis {} (mindestens {}% Abstand). Hebel senken oder Stop enger setzen.",
            e.px,
            e.liq.unwrap_or_default(),
            e.liq_gap_pct
        ));
    }
    if let Some(r) = e.r() {
        if r > e.max_r {
            return fail(format!(
                "Verlust am Notfall-Stop {} USD = {r} R, erlaubt sind höchstens {} R",
                e.loss_usd(),
                e.max_r
            ));
        }
    }
    Ok(())
}

pub fn check(c: &Context, orders: &[Check]) -> Result<()> {
    let fail = |m: String| Err(AppError::Risk(m));
    if let Some(e) = &c.emergency {
        check_emergency(e)?;
    }
    if c.market.kind == MarketKind::Outcome {
        return fail(tr!("Outcome-Märkte sind nicht handelbar"));
    }
    if c.market.delisted && orders.iter().any(|o| !o.reduce_only) {
        return fail(tr!("Markt ist delistet, nur reduzierende Orders erlaubt"));
    }
    let opening: Decimal = orders.iter().filter(|o| !o.reduce_only).map(|o| o.px * o.sz).sum();
    if !c.closing && opening > c.limits.max_order_usd {
        return fail(tr!(
            "Ordergröße {} USD über dem Limit von {} USD",
            opening.round_dp(2),
            c.limits.max_order_usd
        ));
    }
    if c.market.kind == MarketKind::Perp {
        if let Some(lev) = c.leverage {
            let cap = c.limits.max_leverage.min(c.market.max_leverage.unwrap_or(c.limits.max_leverage));
            if lev > cap && orders.iter().any(|o| !o.reduce_only) {
                return fail(tr!("Hebel {}x über dem Limit von {}x", lev, cap));
            }
        }
    }
    if let Some(mark) = c.mark.filter(|m| !m.is_zero()) {
        for o in orders.iter().filter(|o| !o.is_trigger) {
            let dev = ((o.px - mark) / mark * Decimal::ONE_HUNDRED).abs();
            let adverse = if o.is_buy { o.px > mark } else { o.px < mark };
            let limit = c.limits.max_price_deviation_pct;
            if adverse && dev > limit {
                return fail(tr!(
                    "Preis weicht {}% vom Mark-Preis ab (Limit {}%)",
                    dev.round_dp(2),
                    limit
                ));
            }
            if !adverse && !o.is_market && dev > limit * Decimal::TEN && !o.reduce_only {
                return fail(tr!("Limitpreis {}% vom Mark entfernt, bitte prüfen", dev.round_dp(2)));
            }
        }
    }
    for o in orders.iter().filter(|o| o.reduce_only) {
        if c.market.kind == MarketKind::Spot {
            return fail(tr!("Reduce-only gibt es nur für Perps"));
        }
        let Some(p) = c.position else {
            return fail(tr!("Reduce-only ohne offene Position"));
        };
        if o.is_buy == p.is_long {
            return fail(tr!("Reduce-only-Order zeigt in Richtung der Position"));
        }
        if !o.is_trigger && o.sz > p.size {
            return fail(tr!("Reduce-only-Größe {} größer als die Position {}", o.sz, p.size));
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
