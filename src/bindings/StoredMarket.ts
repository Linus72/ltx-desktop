import type { Market } from "./Market";

export type StoredMarket = { market: Market, firstSeen: number, lastSeen: number, delisted: boolean, };
