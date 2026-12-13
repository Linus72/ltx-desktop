import { create } from "zustand";
import type { Notice } from "../bindings";
import { LOCKED_MSG } from "../lib/ipc";
import { t } from "../lib/i18n";

export interface Toast extends Notice {
  id: number;
}

interface NoticeState {
  toasts: Toast[];
  push: (n: Notice) => void;
  dismiss: (id: number) => void;
}

let seq = 1;

export const useNotices = create<NoticeState>((set) => ({
  toasts: [],
  push: (n) => {
    if (n.body === LOCKED_MSG || n.body === t(LOCKED_MSG)) return;
    const id = seq++;
    set((s) => ({ toasts: [...s.toasts.slice(-4), { ...n, id }] }));
    setTimeout(() => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })), 6000);
  },
  dismiss: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
}));
