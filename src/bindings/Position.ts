import type { PositionTp } from "./PositionTp";

export type Position = { marketId: string, coin: string, dex: string, szi: string, size: string, isLong: boolean, entryPx: string | null, markPx: string | null, positionValue: string, unrealizedPnl: string, roePct: string, liqPx: string | null, marginUsed: string, leverage: number, isCross: boolean, maxLeverage: number | null, fundingSinceOpen: string | null, tp: string | null, sl: string | null, tpPnl: string | null, slPnl: string | null, tps: Array<PositionTp>, };
