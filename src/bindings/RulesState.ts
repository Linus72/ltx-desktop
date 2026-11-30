import type { PendingRules } from "./PendingRules";
import type { RiskRules } from "./RiskRules";

export type RulesState = { active: RiskRules, pending: PendingRules | null, };
