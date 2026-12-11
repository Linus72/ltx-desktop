import type { ExecBucket } from "./ExecBucket";
import type { ExecFillRow } from "./ExecFillRow";

export type ExecReport = { month: string, from: number, to: number, total: ExecBucket, byMarket: Array<ExecBucket>, byKind: Array<ExecBucket>, byHour: Array<ExecBucket>, fills: Array<ExecFillRow>, fillsTotal: number, fundingError: string | null, };
