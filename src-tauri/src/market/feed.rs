use super::book::OrderBook;
use super::tape::Tape;
use crate::exchange::{BookUpdate, Exchange, StreamEvent};
use crate::types::{Candle, MarketBatch, MarketCtx};
use rust_decimal::Decimal;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;

pub fn flush_every(fps: u32) -> Duration {
    Duration::from_micros(1_000_000 / u64::from(fps.clamp(10, 120)))
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedParams {
    pub interval: Option<String>,
    pub depth: usize,
    pub step: Decimal,
    pub min_usd: Decimal,
    pub flush: Duration,
}

#[derive(Default)]
pub struct FeedShared {
    pub book: parking_lot::RwLock<OrderBook>,
}

pub fn spawn<F>(
    ex: Arc<dyn Exchange>,
    coin: String,
    mut params: watch::Receiver<FeedParams>,
    shared: Arc<FeedShared>,
    send: F,
) -> tokio::task::JoinHandle<()>
where
    F: Fn(MarketBatch) -> bool + Send + 'static,
{
    tokio::spawn(async move {
        let mut book_rx = ex.book_stream(&coin);
        let mut trade_rx = ex.trade_stream(&coin);
        let mut ctx_rx = ex.ctx_stream(&coin);
        let mut p = params.borrow().clone();
        let mut candle_rx = p.interval.as_ref().map(|i| ex.candle_stream(&coin, i));
        let mut tape = Tape::default();
        let mut pending = MarketBatch::default();
        let mut book_dirty = false;
        let mut dirty = false;
        let mut last_candle: Option<Candle> = None;
        let mut last_ctx: Option<MarketCtx> = None;
        let mut flush = tokio::time::interval(p.flush);
        flush.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                _ = flush.tick() => {
                    if book_dirty {
                        let b = shared.book.read();
                        if b.ready {
                            pending.book = Some(b.view(p.depth, p.step));
                            dirty = true;
                        }
                        book_dirty = false;
                    }
                    if dirty {
                        let batch = std::mem::take(&mut pending);
                        dirty = false;
                        if !send(batch) { break; }
                    }
                }
                changed = params.changed() => {
                    if changed.is_err() { break; }
                    let np = params.borrow().clone();
                    if np.interval != p.interval {
                        candle_rx = np.interval.as_ref().map(|i| ex.candle_stream(&coin, i));
                        last_candle = None;
                    }
                    if np.flush != p.flush {
                        flush = tokio::time::interval(np.flush);
                        flush.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                    }
                    p = np;
                    book_dirty = true;
                }
                ev = book_rx.recv() => match ev {
                    Some(StreamEvent::Data(u)) => {
                        let mut b = shared.book.write();
                        match u {
                            BookUpdate::Snapshot { bids, asks, time } => b.snapshot(bids, asks, time),
                            BookUpdate::Diff { bids_removed, asks_removed, bids, asks, time } => {
                                if b.ready {
                                    b.remove_indexes(true, &bids_removed);
                                    b.remove_indexes(false, &asks_removed);
                                    for l in bids { b.upsert(true, l.px, l.sz); }
                                    for l in asks { b.upsert(false, l.px, l.sz); }
                                    b.time = time;
                                }
                            }
                        }
                        book_dirty = true;
                    }
                    Some(StreamEvent::Reset) => { shared.book.write().clear(); book_dirty = true; }
                    None => break,
                },
                ev = trade_rx.recv() => match ev {
                    Some(StreamEvent::Data(list)) => {
                        for t in list {
                            if let Some(tt) = tape.push(t.px, t.sz, t.side, t.time, t.tid) {
                                if tt.px * tt.sz >= p.min_usd {
                                    pending.trades.insert(0, tt);
                                }
                            }
                        }
                        dirty = true;
                    }
                    Some(StreamEvent::Reset) => {
                        tape.clear();
                        pending.trades.clear();
                        pending.trades_reset = true;
                        dirty = true;
                    }
                    None => break,
                },
                ev = async { match candle_rx.as_mut() { Some(rx) => rx.recv().await, None => std::future::pending().await } } => {
                    if let Some(StreamEvent::Data(c)) = ev {
                        if last_candle.as_ref() != Some(&c) {
                            last_candle = Some(c.clone());
                            pending.candle = Some(c);
                            dirty = true;
                        }
                    }
                }
                ev = ctx_rx.recv() => {
                    if let Some(StreamEvent::Data(c)) = ev {
                        if last_ctx.as_ref() != Some(&c) {
                            last_ctx = Some(c.clone());
                            pending.ctx = Some(c);
                            dirty = true;
                        }
                    }
                }
            }
        }
        tracing::debug!(coin = %coin, "Marktfeed beendet");
    })
}
