import { create } from "zustand";
import type { AccountInfo, AccountSnapshot } from "../bindings";
import { ipc } from "../lib/ipc";

interface AccountState {
  accounts: AccountInfo[];
  snap: AccountSnapshot;
  setSnap: (s: AccountSnapshot) => void;
  reloadAccounts: () => Promise<void>;
}

export const EMPTY_SNAPSHOT: AccountSnapshot = {
  active: null,
  summary: {
    perpValue: "0",
    spotValue: "0",
    totalValue: "0",
    marginUsed: "0",
    withdrawable: "0",
    unrealizedPnl: "0",
    marginRatioPct: null,
    marginUsagePct: null,
  },
  margins: [],
  positions: [],
  openOrders: [],
  fills: [],
  fundings: [],
  balances: [],
  asset: null,
  fees: null,
  twaps: [],
  loading: false,
  error: null,
};

export const useAccount = create<AccountState>((set) => ({
  accounts: [],
  snap: EMPTY_SNAPSHOT,
  setSnap: (snap) => set({ snap }),
  reloadAccounts: async () => {
    const [accounts, snap] = await Promise.all([ipc.listAccounts(), ipc.getAccount()]);
    set({ accounts, snap });
  },
}));
