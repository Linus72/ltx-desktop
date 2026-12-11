import { create } from "zustand";
import type { PositionPlan, ProState } from "../bindings";
import { ipc } from "../lib/ipc";

interface ProStore {
  s: ProState | null;
  set: (s: ProState) => void;
  load: () => Promise<void>;
}

export const usePro = create<ProStore>((set) => ({
  s: null,
  set: (s) => set({ s }),
  load: async () => {
    const s = await ipc.proState().catch(() => null);
    if (s) set({ s });
  },
}));

export function planFor(coin: string): PositionPlan | undefined {
  return usePro.getState().s?.plans.find((p) => p.coin === coin && p.state !== "closed");
}

export function usePlan(coin: string | undefined): PositionPlan | undefined {
  return usePro((x) => (coin ? x.s?.plans.find((p) => p.coin === coin && p.state !== "closed") : undefined));
}
