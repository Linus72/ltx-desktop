import type { LicenseState } from "./LicenseState";

export type LicenseStatus = { state: LicenseState, name: string | null, id: string | null, issued: number | null, expires: number | null, error: string | null, };
