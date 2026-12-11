import { create } from "zustand";
import { ipc } from "../lib/ipc";

interface LockState {
  locked: boolean;
  set: (locked: boolean) => void;
  load: () => Promise<void>;
}

export const useLock = create<LockState>((set) => ({
  locked: false,
  set: (locked) => set({ locked }),
  load: async () => set({ locked: await ipc.appLockState() }),
}));

const PING_MS = 15_000;
let last = 0;

export function installActivity() {
  const ping = () => {
    if (useLock.getState().locked) return;
    const now = Date.now();
    if (now - last < PING_MS) return;
    last = now;
    void ipc.appActivity().catch(() => undefined);
  };
  for (const ev of ["pointerdown", "pointermove", "keydown", "wheel"]) {
    window.addEventListener(ev, ping, { passive: true, capture: true });
  }
  ping();
}
