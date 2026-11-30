import { create } from "zustand";
import { ipc } from "../lib/ipc";

export type BookMode = "stack" | "tabs" | "split";

export interface TradeLayout {
  bookW: number;
  panelW: number;
  bottomH: number;
  bookSplit: number;
  panelSide: "left" | "right";
  bookMode: BookMode;
  showBook: boolean;
  showTrades: boolean;
  showAccount: boolean;
  showBottom: boolean;
  preset: string;
}

export const PRESETS: { id: string; name: string; hint: string; l: Omit<TradeLayout, "preset"> }[] = [
  {
    id: "standard",
    name: "Standard",
    hint: "Chart, Buch und Trades gestapelt, Order-Panel rechts.",
    l: { bookW: 300, panelW: 300, bottomH: 240, bookSplit: 0.62, panelSide: "right", bookMode: "stack", showBook: true, showTrades: true, showAccount: true, showBottom: true },
  },
  {
    id: "profi",
    name: "Profi",
    hint: "Buch und Trades nebeneinander, maximale Information.",
    l: { bookW: 540, panelW: 290, bottomH: 220, bookSplit: 0.55, panelSide: "right", bookMode: "split", showBook: true, showTrades: true, showAccount: true, showBottom: true },
  },
  {
    id: "scalper",
    name: "Scalper",
    hint: "Order-Panel links, großes Buch für schnelle Klicks.",
    l: { bookW: 340, panelW: 300, bottomH: 200, bookSplit: 0.72, panelSide: "left", bookMode: "stack", showBook: true, showTrades: true, showAccount: false, showBottom: true },
  },
  {
    id: "kompakt",
    name: "Kompakt",
    hint: "Buch und Trades als Tabs, viel Platz für den Chart.",
    l: { bookW: 280, panelW: 280, bottomH: 200, bookSplit: 0.62, panelSide: "right", bookMode: "tabs", showBook: true, showTrades: true, showAccount: true, showBottom: true },
  },
  {
    id: "chart",
    name: "Chart-Fokus",
    hint: "Fast nur Chart und Order-Panel.",
    l: { bookW: 260, panelW: 280, bottomH: 180, bookSplit: 0.62, panelSide: "right", bookMode: "tabs", showBook: true, showTrades: false, showAccount: false, showBottom: false },
  },
];

const DEFAULT: TradeLayout = { ...PRESETS[0]!.l, preset: "standard" };
const KEY = "layout:trade";

interface LayoutState extends TradeLayout {
  set: (p: Partial<TradeLayout>) => void;
  applyPreset: (id: string) => void;
  reset: () => void;
  load: () => Promise<void>;
}

let timer: ReturnType<typeof setTimeout> | undefined;
function persist(l: TradeLayout) {
  clearTimeout(timer);
  timer = setTimeout(() => void ipc.setKv(KEY, l), 400);
}

function pick(s: LayoutState): TradeLayout {
  const { bookW, panelW, bottomH, bookSplit, panelSide, bookMode, showBook, showTrades, showAccount, showBottom, preset } = s;
  return { bookW, panelW, bottomH, bookSplit, panelSide, bookMode, showBook, showTrades, showAccount, showBottom, preset };
}

export const useLayout = create<LayoutState>((set, get) => ({
  ...DEFAULT,
  set: (p) => {
    set({ ...p, preset: p.preset ?? "eigen" });
    persist(pick(get()));
  },
  applyPreset: (id) => {
    const p = PRESETS.find((x) => x.id === id) ?? PRESETS[0]!;
    set({ ...p.l, preset: p.id });
    persist(pick(get()));
  },
  reset: () => {
    set(DEFAULT);
    persist(DEFAULT);
  },
  load: async () => {
    const l = await ipc.getKv<Partial<TradeLayout>>(KEY).catch(() => null);
    if (l) set({ ...DEFAULT, ...l });
  },
}));
