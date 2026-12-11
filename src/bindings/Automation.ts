import type { PartialExit } from "./PartialExit";
import type { TrailKind } from "./TrailKind";

export type Automation = { breakeven: boolean, beAtR: string, beBufferBps: string, beDone: boolean, partials: Array<PartialExit>, trail: TrailKind, trailPct: string, atrMult: string, interval: string, swingLookback: number, trailOid: number | null, trailBest: string | null, timeStopMin: number | null, timeStopR: string, bestR: string, timeDone: boolean, };
