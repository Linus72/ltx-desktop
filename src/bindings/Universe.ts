import type { MarketEntry } from "./MarketEntry";
import type { PerpDexInfo } from "./PerpDexInfo";

export type Universe = { markets: Array<MarketEntry>, perpDexs: Array<PerpDexInfo>, categories: Array<string>, updatedAt: number, };
