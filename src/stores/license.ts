import { create } from "zustand";
import type { LicenseStatus } from "../bindings";
import { ipc } from "../lib/ipc";

interface LicenseStore {
  status: LicenseStatus | null;
  pro: boolean;
  set: (s: LicenseStatus) => void;
  load: () => Promise<void>;
}

export const useLicense = create<LicenseStore>((set) => ({
  status: null,
  pro: false,
  set: (status) => set({ status, pro: status.state === "valid" }),
  load: async () => {
    try {
      const status = await ipc.licenseStatus();
      set({ status, pro: status.state === "valid" });
    } catch {
      set({ pro: false });
    }
  },
}));

export function useLicensed(): boolean {
  return useLicense((s) => s.pro);
}

export function licensed(): boolean {
  return useLicense.getState().pro;
}
