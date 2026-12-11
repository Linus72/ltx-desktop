import type { FilterHits } from "./FilterHits";
import type { ScreenerRow } from "./ScreenerRow";

export type ScreenerBatch = { full: boolean, rows: Array<ScreenerRow>, removed: Array<string>, hits: Array<FilterHits>, candlesLoaded: number, markets: number, };
