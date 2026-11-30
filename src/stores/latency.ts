import { create } from "zustand";

export interface OrderTiming {
  coreUs: number;
  exchangeMs: number;
  totalMs: number;
  viaWs: boolean;
}

export const useLatency = create<{ last: OrderTiming | null; set: (t: OrderTiming) => void }>((set) => ({
  last: null,
  set: (t) => set({ last: t }),
}));

export const fmtCore = (us: number) => (us < 1000 ? `${us} µs` : `${(us / 1000).toFixed(1)} ms`);
