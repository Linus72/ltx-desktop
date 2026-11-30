import type { BookView } from "./BookView";
import type { Candle } from "./Candle";
import type { MarketCtx } from "./MarketCtx";
import type { TapeTrade } from "./TapeTrade";

export type MarketBatch = { book: BookView | null, trades: Array<TapeTrade>, tradesReset: boolean, candle: Candle | null, ctx: MarketCtx | null, };
