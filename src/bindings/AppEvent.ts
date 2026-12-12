import type { AccountSnapshot } from "./AccountSnapshot";
import type { AlgoState } from "./AlgoState";
import type { ConnectionInfo } from "./ConnectionInfo";
import type { Fill } from "./Fill";
import type { LicenseStatus } from "./LicenseStatus";
import type { MarketCtx } from "./MarketCtx";
import type { Notice } from "./Notice";
import type { ProState } from "./ProState";
import type { UniverseDiff } from "./UniverseDiff";
import type { UpdateStatus } from "./UpdateStatus";

export type AppEvent = { "type": "connection", "data": ConnectionInfo } | { "type": "ctxs", "data": Array<[string, MarketCtx]> } | { "type": "universeChanged", "data": UniverseDiff } | { "type": "notice", "data": Notice } | { "type": "account", "data": AccountSnapshot } | { "type": "fills", "data": Array<Fill> } | { "type": "alertsChanged" } | { "type": "riskChanged" } | { "type": "journalChanged" } | { "type": "update", "data": UpdateStatus } | { "type": "pro", "data": ProState } | { "type": "algo", "data": AlgoState } | { "type": "alarm", "data": Notice } | { "type": "locked", "data": boolean } | { "type": "license", "data": LicenseStatus };
