import { create } from "zustand";

export const useChartView = create<{ max: boolean; setMax: (max: boolean) => void }>((set) => ({
  max: false,
  setMax: (max) => set({ max }),
}));
