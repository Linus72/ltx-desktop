import type { MarginRule } from "./MarginRule";
import type { MarginTier } from "./MarginTier";
import type { MarketKind } from "./MarketKind";

export type MarketEntry = { firstSeen: number, isNew: boolean, favorite: boolean, id: string, kind: MarketKind, coin: string, display: string, base: string, quote: string, dex: string, assetId: number, szDecimals: number, pxDecimals: number, maxLeverage: number | null, marginTiers: Array<MarginTier>, marginRule: MarginRule, delisted: boolean, categories: Array<string>, isCanonical: boolean, };
