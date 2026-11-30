import { create } from "zustand";
import type { Alert } from "../bindings";
import { ipc } from "../lib/ipc";

interface AlertsState {
  list: Alert[];
  load: () => Promise<void>;
}

export const useAlerts = create<AlertsState>((set) => ({
  list: [],
  load: async () => set({ list: await ipc.listAlerts().catch(() => []) }),
}));
