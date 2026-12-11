import type { PreviewLeg } from "./PreviewLeg";
import type { StopMode } from "./StopMode";
import type { TpLevelPreview } from "./TpLevelPreview";

export type OrderPreview = { px: string | null, triggerPx: string | null, sz: string | null, notional: string | null, tp: string | null, sl: string | null, tpPnl: string | null, tpRoe: string | null, slPnl: string | null, slRoe: string | null, rewardRisk: string | null, tpLevels: Array<TpLevelPreview>, margin: string | null, liqPx: string | null, fee: string | null, estPx: string | null, slippagePct: string | null, legs: Array<PreviewLeg>, warnings: Array<string>, errors: Array<string>, tick: string, lot: string, stopMode: StopMode, emergencyPx: string | null, emergencyLossUsd: string | null, emergencyR: string | null, liqGapPct: string | null, };
