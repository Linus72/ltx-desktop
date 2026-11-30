
export type VaultInfo = { address: string, name: string, leader: string, description: string, aprPct: string | null, tvl: string | null, userEquity: string | null, maxWithdrawable: string | null, allowDeposits: boolean, isClosed: boolean, followers: number, pnlHistory: Array<[number, string]>, };
