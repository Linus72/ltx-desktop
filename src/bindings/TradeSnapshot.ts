import type { Candle } from "./Candle";

export type TradeSnapshot = { interval: string, candles: Array<Candle>, entry: string | null, stop: string | null, target: string | null, exit: string | null, };
