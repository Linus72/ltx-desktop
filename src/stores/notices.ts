import { create } from "zustand";
import type { Notice } from "../bindings";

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
    const id = seq++;
    set((s) => ({ toasts: [...s.toasts.slice(-4), { ...n, id }] }));
    setTimeout(() => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })), 6000);
  },
  dismiss: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
}));
