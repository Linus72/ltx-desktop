import type { RiskAsset } from "./RiskAsset";

export type PortfolioRisk = { assets: Array<RiskAsset>, matrix: Array<Array<string | null>>, netUsd: string, grossUsd: string, betaNetUsd: string, missing: Array<string>, days: number, benchmark: string, };
