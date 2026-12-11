import { create } from "zustand";
import type { Automation, OrderKind, OrderPreview, Side, SizeUnit, StopMode, Tif } from "../bindings";

export interface TpRow {
  px: string;
  pct: string;
}

export const SINGLE_TP: TpRow[] = [{ px: "", pct: "100" }];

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
  tps: TpRow[];
  sl: string;
  stopMode: StopMode | null;
  auto: Automation | null;
  targets: { px: string; pct: string }[];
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
  tps: SINGLE_TP,
  sl: "",
  stopMode: null,
  auto: null,
  targets: [],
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
