import type { ConnIssue } from "./ConnIssue";
import type { ConnStatus } from "./ConnStatus";
import type { Network } from "./Network";

export type ConnectionInfo = { status: ConnStatus, latencyMs: number | null, network: Network, stale: boolean, reconnects: number, issue: ConnIssue | null, };
