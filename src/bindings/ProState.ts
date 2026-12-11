import type { PositionPlan } from "./PositionPlan";
import type { ProtectionRow } from "./ProtectionRow";

export type ProState = { plans: Array<PositionPlan>, protection: Array<ProtectionRow>, unprotected: number, wsDownSince: number | null, awake: boolean, };
