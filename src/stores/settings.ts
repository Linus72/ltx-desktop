import { create } from "zustand";
import type { Settings } from "../bindings";
import { ipc } from "../lib/ipc";
import { applyAppearance, live } from "../lib/themes";
import { resolveLang, setLang } from "../lib/i18n";

let lastIcon = "";

function apply(s: Settings) {
  setLang(resolveLang(s.language));
  applyAppearance({ theme: s.theme, density: s.density, upRed: s.upRed, accent: s.accent });
  if (live.accent !== lastIcon) {
    lastIcon = live.accent;
    void ipc.applyAppIcon(live.accent).catch(() => {});
  }
}

interface SettingsState {
  s: Settings | null;
  load: () => Promise<void>;
  save: (patch: Partial<Settings>) => Promise<void>;
  setMainnet: (unlock: boolean, confirm?: string) => Promise<void>;
}

export const useSettings = create<SettingsState>((set, get) => ({
  s: null,
  load: async () => {
    const s = await ipc.getSettings();
    apply(s);
    set({ s });
  },
  save: async (patch) => {
    const cur = get().s;
    if (!cur) return;
    apply({ ...cur, ...patch });
    try {
      const next = await ipc.saveSettings({ ...cur, ...patch });
      set({ s: next });
    } catch (e) {
      apply(cur);
      set({ s: { ...cur } });
      throw e;
    }
  },
  setMainnet: async (unlock, confirm = "") => {
    const next = await ipc.setMainnetUnlocked(unlock, confirm);
    set({ s: next });
  },
}));
