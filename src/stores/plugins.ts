import { create } from "zustand";
import type { PluginInfo, PluginKind, PluginState } from "../bindings";
import { ipc } from "../lib/ipc";

interface PluginsStore {
  state: PluginState | null;
  set: (s: PluginState) => void;
  load: () => Promise<void>;
}

export const usePlugins = create<PluginsStore>((set) => ({
  state: null,
  set: (state) => set({ state }),
  load: async () => set({ state: await ipc.pluginState() }),
}));

export function enabledOf(state: PluginState | null, kind: PluginKind): PluginInfo[] {
  return state?.plugins.filter((p) => p.enabled && p.url && p.manifest?.type === kind) ?? [];
}
