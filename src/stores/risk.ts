import { create } from "zustand";
import type { RiskStatus } from "../bindings";
import { ipc } from "../lib/ipc";
import { locale } from "../lib/i18n";

interface RiskState {
  status: RiskStatus | null;
  setups: string[];
  journalRev: number;
  load: () => Promise<void>;
  loadSetups: () => Promise<void>;
  bumpJournal: () => void;
}

let timer: ReturnType<typeof setTimeout> | undefined;

export const useRisk = create<RiskState>((set, get) => ({
  status: null,
  setups: [],
  journalRev: 0,
  load: async () => {
    const status = await ipc.riskStatus().catch(() => null);
    if (status) set({ status });
  },
  loadSetups: async () => {
    const setups = await ipc.journalSetups().catch(() => []);
    set({ setups });
  },
  bumpJournal: () => {
    set((s) => ({ journalRev: s.journalRev + 1 }));
    void get().load();
  },
}));

export function reloadRiskSoon() {
  clearTimeout(timer);
  timer = setTimeout(() => void useRisk.getState().load(), 800);
}

export function remaining(until: number, now = Date.now()): string {
  const m = Math.max(0, Math.ceil((until - now) / 60000));
  if (m >= 60) return `${Math.floor(m / 60)} h ${m % 60} min`;
  return `${m} min`;
}

export function clock(ms: number): string {
  return new Date(ms).toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" });
}
