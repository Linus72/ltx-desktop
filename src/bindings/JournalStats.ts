import type { EquityPoint } from "./EquityPoint";
import type { HeatCell } from "./HeatCell";
import type { SetupRow } from "./SetupRow";

export type JournalStats = { range: string, from: number, to: number, count: number, withR: number, wins: number, losses: number, winRate: string, avgWinR: string | null, avgLossR: string | null, expectancyR: string | null, totalR: string, totalUsd: string, maxDdR: string, equity: Array<EquityPoint>, heat: Array<HeatCell>, setups: Array<SetupRow>, };
