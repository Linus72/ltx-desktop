import type { AlgoKind } from "./AlgoKind";
import type { Side } from "./Side";
import type { StopMode } from "./StopMode";

export type AlgoParams = { marketId: string, side: Side, kind: AlgoKind, total: string, limitPx: string | null, reduceOnly: boolean, jitterPct: string, minutes: number, slices: number, maxSpreadBps: string | null, slippagePct: string | null, visible: string | null, alo: boolean, sl: string | null, stopMode: StopMode | null, };
