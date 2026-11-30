import type { VenueRate } from "./VenueRate";

export type FundingRow = { marketId: string, coin: string, current: string | null, currentAprPct: string | null, venues: Array<VenueRate>, };
