import { create } from "zustand";
import type { MarketCtx, MarketEntry, PerpDexInfo, Universe } from "../bindings";
import { ipc } from "../lib/ipc";

interface MarketsState {
  loaded: boolean;
  markets: MarketEntry[];
  byId: Record<string, MarketEntry>;
  perpDexs: PerpDexInfo[];
  categories: string[];
  ctxs: Record<string, MarketCtx>;
  setUniverse: (u: Universe) => void;
  applyCtxs: (items: [string, MarketCtx][]) => void;
  toggleFavorite: (id: string) => void;
  reload: () => Promise<void>;
}

export const useMarkets = create<MarketsState>((set, get) => ({
  loaded: false,
  markets: [],
  byId: {},
  perpDexs: [],
  categories: [],
  ctxs: {},
  setUniverse: (u) =>
    set({
      loaded: true,
      markets: u.markets,
      byId: Object.fromEntries(u.markets.map((m) => [m.id, m])),
      perpDexs: u.perpDexs,
      categories: u.categories,
    }),
  applyCtxs: (items) =>
    set((s) => {
      const ctxs = { ...s.ctxs };
      for (const [id, c] of items) ctxs[id] = c;
      return { ctxs };
    }),
  toggleFavorite: (id) => {
    const m = get().byId[id];
    if (!m) return;
    const favorite = !m.favorite;
    const next = { ...m, favorite };
    set((s) => ({
      byId: { ...s.byId, [id]: next },
      markets: s.markets.map((x) => (x.id === id ? next : x)),
    }));
    void ipc.setFavorite(id, favorite);
  },
  reload: async () => {
    const [u, ctxs] = await Promise.all([ipc.getUniverse(), ipc.getCtxs()]);
    get().setUniverse(u);
    set({ ctxs: Object.fromEntries(ctxs) });
  },
}));
