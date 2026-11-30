import type { ChecklistItem } from "./ChecklistItem";
import type { PendingRules } from "./PendingRules";
import type { RiskLock } from "./RiskLock";
import type { RiskRules } from "./RiskRules";

export type RiskStatus = { rules: RiskRules, pending: PendingRules | null, lock: RiskLock | null, dayKey: string, dayEndsAt: number, realizedUsd: string, realizedR: string | null, openRiskUsd: string, lossUsed: string, lossLimit: string | null, lossUnit: string, tradesToday: number, maxTrades: number | null, lossStreak: number, streakMax: number | null, checklist: Array<ChecklistItem>, checklistReady: boolean, inHours: boolean, notes: Array<string>, };
