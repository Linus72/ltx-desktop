import type { AlgoLog } from "./AlgoLog";
import type { AlgoParams } from "./AlgoParams";
import type { AlgoStatus } from "./AlgoStatus";
import type { Network } from "./Network";

export type AlgoOrder = { id: number, net: Network, account: string, coin: string, display: string, params: AlgoParams, status: AlgoStatus, reason: string | null, filled: string, avgPx: string | null, slicesSent: number, nextAt: number, clipOid: number | null, clipSz: string | null, clipFilled: string, clipGoneAt: number | null, clipCancelled: boolean, planId: number | null, protectedSz: string, lastFillAt: number, errors: number, checkFrom: number | null, created: number, updated: number, log: Array<AlgoLog>, };
