import type { Network } from "./Network";
import type { PairKind } from "./PairKind";
import type { PairLeg } from "./PairLeg";
import type { PairRatio } from "./PairRatio";
import type { PairStatus } from "./PairStatus";
import type { StopMode } from "./StopMode";

export type Pair = { id: number, net: Network, account: string, kind: PairKind, ratio: PairRatio, beta: string | null, a: PairLeg, b: PairLeg, stopMode: StopMode | null, status: PairStatus, note: string | null, created: number, updated: number, };
