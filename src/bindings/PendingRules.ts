import type { RiskRules } from "./RiskRules";

export type PendingRules = { rules: RiskRules, requestedAt: number, effectiveAt: number, };
