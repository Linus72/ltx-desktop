import { create } from "zustand";
import type { MarketHours } from "../bindings";
import { ipc } from "../lib/ipc";

interface VenueState {
  hours: Record<string, MarketHours>;
  load: () => Promise<void>;
}

export const useVenue = create<VenueState>((set) => ({
  hours: {},
  load: async () => {
    try {
      const list = await ipc.marketHours();
      set({ hours: Object.fromEntries(list.map((h) => [h.marketId, h])) });
    } catch {
      set({ hours: {} });
    }
  },
}));
