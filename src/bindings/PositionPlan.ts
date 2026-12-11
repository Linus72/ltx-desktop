import type { Automation } from "./Automation";
import type { Network } from "./Network";
import type { PlanEvent } from "./PlanEvent";
import type { PlanState } from "./PlanState";
import type { PlanTarget } from "./PlanTarget";
import type { StopMode } from "./StopMode";
import type { TriggerSource } from "./TriggerSource";

export type PositionPlan = { id: number, net: Network, account: string, marketId: string, coin: string, isLong: boolean, mode: StopMode, source: TriggerSource, slippagePct: string, entry: string | null, size: string, initialSize: string, initialStop: string, stop: string, takeProfit: string | null, targets: Array<PlanTarget>, emergency: string | null, emergencyOid: number | null, emergencyGap: string | null, stopOid: number | null, auto: Automation | null, state: PlanState, createdAt: number, updatedAt: number, log: Array<PlanEvent>, };
