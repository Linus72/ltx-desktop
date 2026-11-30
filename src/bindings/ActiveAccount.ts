import type { AccountInfo } from "./AccountInfo";

export type ActiveAccount = { account: AccountInfo, user: string, subAccount: string | null, canTrade: boolean, canSignUser: boolean, };
