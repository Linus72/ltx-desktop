use crate::error::Result;
use crate::market::book::RawLevel;
use crate::network::Network;
use crate::types::{Candle, Market, MarketCtx, PerpDexInfo, Side};
use async_trait::async_trait;
use rust_decimal::Decimal;
use tokio::sync::mpsc;

#[derive(Debug)]
pub enum StreamEvent<T> {
    Data(T),
    Reset,
}

pub type Stream<T> = mpsc::UnboundedReceiver<StreamEvent<T>>;

pub enum BookUpdate {
    Snapshot { bids: Vec<RawLevel>, asks: Vec<RawLevel>, time: i64 },
    Diff {
        bids_removed: Vec<usize>,
        asks_removed: Vec<usize>,
        bids: Vec<RawLevel>,
        asks: Vec<RawLevel>,
        time: i64,
    },
}

#[derive(Debug, Clone)]
pub struct TradeEvent {
    pub px: Decimal,
    pub sz: Decimal,
    pub side: Side,
    pub time: i64,
    pub tid: u64,
}

pub struct UniverseData {
    pub markets: Vec<Market>,
    pub perp_dexs: Vec<PerpDexInfo>,
    pub categories: Vec<String>,
    pub ctxs: Vec<(String, MarketCtx)>,
}

#[async_trait]
pub trait Exchange: Send + Sync {
    fn network(&self) -> Network;

    async fn load_universe(&self) -> Result<UniverseData>;

    async fn candles(&self, coin: &str, interval: &str, start: i64, end: i64) -> Result<Vec<Candle>>;

    fn intervals(&self) -> &'static [&'static str];

    fn book_stream(&self, coin: &str) -> Stream<BookUpdate>;
    fn trade_stream(&self, coin: &str) -> Stream<Vec<TradeEvent>>;
    fn candle_stream(&self, coin: &str, interval: &str) -> Stream<Candle>;
    fn ctx_stream(&self, coin: &str) -> Stream<MarketCtx>;
    fn all_ctx_stream(&self) -> Stream<Vec<(String, MarketCtx)>>;

    fn connection(&self) -> tokio::sync::watch::Receiver<crate::types::ConnectionInfo>;
    fn reconnect(&self) {}
}
