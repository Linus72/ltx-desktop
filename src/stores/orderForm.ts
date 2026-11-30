import { create } from "zustand";
import type { OrderKind, OrderPreview, Side, SizeUnit, Tif } from "../bindings";

export interface OrderForm {
  kind: OrderKind;
  tif: Tif;
  px: string;
  triggerPx: string;
  size: string;
  sizeUnit: SizeUnit;
  sizePct: number;
  reduceOnly: boolean;
  tpsl: boolean;
  tp: string;
  sl: string;
  scaleStart: string;
  scaleEnd: string;
  scaleCount: string;
  scaleSkew: string;
  twapMinutes: string;
  twapRandomize: boolean;
  setup: string;
  previews: { buy: OrderPreview | null; sell: OrderPreview | null };
}

interface FormState extends OrderForm {
  set: (p: Partial<OrderForm>) => void;
  reset: () => void;
}

const INITIAL: OrderForm = {
  kind: "limit",
  tif: "Gtc",
  px: "",
  triggerPx: "",
  size: "",
  sizeUnit: "base",
  sizePct: 0,
  reduceOnly: false,
  tpsl: false,
  tp: "",
  sl: "",
  scaleStart: "",
  scaleEnd: "",
  scaleCount: "5",
  scaleSkew: "1",
  twapMinutes: "30",
  twapRandomize: true,
  setup: "",
  previews: { buy: null, sell: null },
};

export const useOrderForm = create<FormState>((set) => ({
  ...INITIAL,
  set: (p) => set(p),
  reset: () => set({ ...INITIAL }),
}));

export type { Side };
