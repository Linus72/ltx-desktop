import { create } from "zustand";
import type { BookView, Candle, MarketBatch, MarketCtx, TapeTrade } from "../bindings";
import { ipc } from "../lib/ipc";

const TAPE_MAX = 200;
const PREFS = "trade:prefs";

interface Prefs {
  perpId: string;
  spotId: string;
  interval: string;
}

interface TradeState extends Prefs {
  feedMarket: string | null;
  book: BookView | null;
  trades: TapeTrade[];
  candle: Candle | null;
  ctx: MarketCtx | null;
  step: string | null;
  steps: string[];
  tapeMin: string;
  setTapeMin: (v: string) => void;
  picked: { px: string; seq: number } | null;
  pickedSize: { sz: string; seq: number } | null;
  pickSize: (sz: string) => void;
  setMarket: (kind: "perp" | "spot", id: string) => void;
  setInterval: (i: string) => void;
  setStep: (s: string | null) => void;
  setSteps: (s: string[]) => void;
  pickPrice: (px: string) => void;
  resetFeed: (marketId: string) => void;
  applyBatch: (marketId: string, b: MarketBatch) => void;
  loadPrefs: () => Promise<void>;
}

function persist(s: Prefs) {
  void ipc.setKv(PREFS, { perpId: s.perpId, spotId: s.spotId, interval: s.interval });
}

export const useTrade = create<TradeState>((set, get) => ({
  perpId: "perp:BTC",
  spotId: "",
  interval: "15m",
  feedMarket: null,
  book: null,
  trades: [],
  candle: null,
  ctx: null,
  step: null,
  steps: [],
  tapeMin: "0",
  setTapeMin: (tapeMin) => set({ tapeMin }),
  picked: null,
  pickedSize: null,
  pickSize: (sz) => set((s) => ({ pickedSize: { sz, seq: (s.pickedSize?.seq ?? 0) + 1 } })),
  setMarket: (kind, id) => {
    set(kind === "perp" ? { perpId: id, step: null } : { spotId: id, step: null });
    persist(get());
  },
  setInterval: (interval) => {
    set({ interval, candle: null });
    persist(get());
  },
  setStep: (step) => set({ step }),
  setSteps: (steps) => set({ steps }),
  pickPrice: (px) => set((s) => ({ picked: { px, seq: (s.picked?.seq ?? 0) + 1 } })),
  resetFeed: (marketId) => set({ feedMarket: marketId, book: null, trades: [], candle: null, ctx: null }),
  applyBatch: (marketId, b) => {
    if (get().feedMarket !== marketId) return;
    const patch: Partial<TradeState> = {};
    if (b.book) patch.book = b.book;
    if (b.ctx) patch.ctx = b.ctx;
    if (b.candle) patch.candle = b.candle;
    if (b.tradesReset || b.trades.length) {
      const prev = b.tradesReset ? [] : get().trades;
      patch.trades = b.trades.concat(prev).slice(0, TAPE_MAX);
    }
    set(patch);
  },
  loadPrefs: async () => {
    const p = await ipc.getKv<Prefs>(PREFS).catch(() => null);
    if (p) set({ perpId: p.perpId || "perp:BTC", spotId: p.spotId || "", interval: p.interval || "15m" });
  },
}));
