import type { StopMode } from "./StopMode";

export type ProtectionRow = { marketId: string, coin: string, protected: boolean, mode: StopMode | null, reason: string, };
