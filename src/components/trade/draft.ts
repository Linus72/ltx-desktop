import type { OrderDraft, Side } from "../../bindings";
import type { OrderForm } from "../../stores/orderForm";
import { tpPayload } from "./TpLevels";
import { licensed } from "../../stores/license";

const opt = (s: string) => (s.trim() === "" || s === "." ? null : s);

export function buildDraft(f: OrderForm, marketId: string, side: Side): OrderDraft {
  const pro = licensed();
  return {
    marketId,
    side,
    kind: f.kind,
    tif: f.tif,
    px: opt(f.px),
    triggerPx: opt(f.triggerPx),
    size: f.sizePct > 0 ? null : opt(f.size),
    sizeUnit: f.sizeUnit,
    sizePct: f.sizePct > 0 ? String(f.sizePct) : null,
    reduceOnly: f.reduceOnly,
    tp: f.tpsl ? tpPayload(f.tps).tp : null,
    tps: f.tpsl ? (tpPayload(f.tps).tps ?? undefined) : undefined,
    sl: f.tpsl ? opt(f.sl) : null,
    stopMode: pro && f.tpsl && f.stopMode ? f.stopMode : undefined,
    auto: pro && f.tpsl && f.auto ? f.auto : undefined,
    targets: pro && f.tpsl ? f.targets.filter((t) => opt(t.px) && opt(t.pct)).map((t) => ({ px: t.px, pct: t.pct })) : undefined,
    scale:
      f.kind === "scale" && opt(f.scaleStart) && opt(f.scaleEnd)
        ? { startPx: f.scaleStart, endPx: f.scaleEnd, count: Number(f.scaleCount) || 2, skew: opt(f.scaleSkew) ?? "1" }
        : null,
    twap: f.kind === "twap" ? { minutes: Number(f.twapMinutes) || 5, randomize: f.twapRandomize } : null,
    setup: f.setup || undefined,
  };
}
