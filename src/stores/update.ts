import { create } from "zustand";
import type { UpdateStatus } from "../bindings";
import { ipc } from "../lib/ipc";

export const useUpdate = create<{ status: UpdateStatus; set: (s: UpdateStatus) => void; load: () => Promise<void> }>((set) => ({
  status: { state: "idle" },
  set: (status) => set({ status }),
  load: async () => set({ status: await ipc.updateStatus() }),
}));
