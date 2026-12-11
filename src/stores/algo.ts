import { create } from "zustand";
import type { AlgoState } from "../bindings";
import { ipc } from "../lib/ipc";

interface AlgoStore {
  s: AlgoState | null;
  set: (s: AlgoState) => void;
  load: () => Promise<void>;
}

export const useAlgo = create<AlgoStore>((set) => ({
  s: null,
  set: (s) => set({ s }),
  load: async () => {
    const s = await ipc.algoState().catch(() => null);
    if (s) set({ s });
  },
}));
