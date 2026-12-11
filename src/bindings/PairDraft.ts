import type { PairKind } from "./PairKind";
import type { PairRatio } from "./PairRatio";
import type { StopMode } from "./StopMode";

export type PairDraft = { kind: PairKind, a: string, b: string, longA: boolean, notional: string, ratio: PairRatio, stopPctA: string | null, stopPctB: string | null, stopMode: StopMode | null, };
