import type { StopMode } from "./StopMode";
import type { TriggerSource } from "./TriggerSource";

export type ProSettings = { stopMode: StopMode, triggerSource: TriggerSource, stealthSlippagePct: string, emergencyFactor: string, emergencyLiqGapPct: string, emergencyMaxR: string, materializeAfterSecs: number, keepAwake: boolean, disconnectAlarm: boolean, };
