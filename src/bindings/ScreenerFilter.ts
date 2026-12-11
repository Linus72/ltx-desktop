import type { ScreenerCond } from "./ScreenerCond";

export type ScreenerFilter = { id: number, name: string, conds: Array<ScreenerCond>, alarm: boolean, builtin: boolean, };
