import type { CmpOp } from "./CmpOp";
import type { ScreenerCol } from "./ScreenerCol";

export type ScreenerCond = { col: ScreenerCol, op: CmpOp, value: string, };
