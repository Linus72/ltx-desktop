import type { MarketKind } from "./MarketKind";

export type ScreenerRow = { marketId: string, coin: string, display: string, kind: MarketKind, dex: string, px: string | null, chg5m: string | null, chg1h: string | null, chg24h: string | null, vol24h: string | null, relVol: string | null, funding: string | null, fundingPred: string | null, oiUsd: string | null, oiChg1h: string | null, distHighPct: string | null, distLowPct: string | null, markOraclePct: string | null, maxLev: number | null, isNew: boolean, breakout: boolean, };
