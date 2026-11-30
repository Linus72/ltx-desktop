import type { Network } from "./Network";
import type { SubAccountInfo } from "./SubAccountInfo";
import type { WalletMode } from "./WalletMode";

export type AccountInfo = { id: string, label: string, address: string, mode: WalletMode, agentAddress: string | null, network: Network, subAccounts: Array<SubAccountInfo>, createdAt: number, };
