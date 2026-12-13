import { LineStyle, type IChartApi, type IPriceLine, type ISeriesApi } from "lightweight-charts";
import type { AccountSnapshot, OpenOrder, PositionPlan } from "../../bindings";
import { ipc } from "../../lib/ipc";
import { act } from "../../lib/actions";
import { T } from "../../lib/theme";
import { t } from "../../lib/i18n";

interface OrderLine {
  order: OpenOrder;
  line: IPriceLine;
  price: number;
}

export class TradeLines {
  private lines: IPriceLine[] = [];
  private orders: OrderLine[] = [];
  private drag: OrderLine | null = null;
  private sig = "";

  constructor(
    private chart: IChartApi,
    private series: ISeriesApi<"Candlestick">,
    private el: HTMLElement,
  ) {
    el.addEventListener("pointerdown", this.onDown, true);
    window.addEventListener("pointermove", this.onMove);
    window.addEventListener("pointerup", this.onUp);
  }

  dispose() {
    this.el.removeEventListener("pointerdown", this.onDown, true);
    window.removeEventListener("pointermove", this.onMove);
    window.removeEventListener("pointerup", this.onUp);
    this.clear();
  }

  private clear() {
    for (const l of this.lines) this.series.removePriceLine(l);
    for (const o of this.orders) this.series.removePriceLine(o.line);
    this.lines = [];
    this.orders = [];
  }

  update(snap: AccountSnapshot, marketId: string, canDrag: boolean, plan?: PositionPlan) {
    if (this.drag) return;
    const pos = snap.positions.find((p) => p.marketId === marketId);
    const orders = snap.openOrders.filter((o) => o.marketId === marketId);
    const local = plan && plan.mode === "stealth" && plan.state !== "closed" ? plan : undefined;
    const sig = JSON.stringify([
      pos?.entryPx,
      pos?.liqPx,
      pos?.szi,
      orders.map((o) => [o.oid, o.limitPx, o.triggerPx, o.sz]),
      local ? [local.stop, local.takeProfit, local.emergencyOid] : null,
    ]);
    if (sig === this.sig) return;
    this.sig = sig;
    this.clear();
    this.canDrag = canDrag;
    if (pos?.entryPx) {
      this.lines.push(
        this.series.createPriceLine({
          price: Number(pos.entryPx),
          color: pos.isLong ? T.long : T.short,
          lineWidth: 1,
          lineStyle: LineStyle.Solid,
          axisLabelVisible: true,
          title: `Pos ${pos.szi}`,
        }),
      );
    }
    if (pos?.liqPx) {
      this.lines.push(
        this.series.createPriceLine({
          price: Number(pos.liqPx),
          color: T.warning,
          lineWidth: 1,
          lineStyle: LineStyle.Dashed,
          axisLabelVisible: true,
          title: "Liq",
        }),
      );
    }
    if (local) {
      this.lines.push(
        this.series.createPriceLine({
          price: Number(local.stop),
          color: T.short,
          lineWidth: 2,
          lineStyle: LineStyle.Dashed,
          axisLabelVisible: true,
          title: t("SL lokal"),
        }),
      );
      if (local.takeProfit) {
        this.lines.push(
          this.series.createPriceLine({
            price: Number(local.takeProfit),
            color: T.long,
            lineWidth: 2,
            lineStyle: LineStyle.Dashed,
            axisLabelVisible: true,
            title: t("TP lokal"),
          }),
        );
      }
    }
    for (const o of orders) {
      const price = Number(o.isTrigger && o.triggerPx ? o.triggerPx : o.limitPx);
      const emergency = local?.emergencyOid != null && o.oid === local.emergencyOid;
      const kind = o.isTrigger ? (o.orderType.toLowerCase().includes("take") ? "TP" : "SL") : o.isBuy ? t("Kauf") : t("Verkauf");
      const label = emergency ? t("Notfall") : o.isTrigger ? t("{kind} Börse", { kind }) : kind;
      const line = this.series.createPriceLine({
        price,
        color: emergency ? T.warning : o.isBuy ? T.long : T.short,
        lineWidth: 1,
        lineStyle: emergency ? LineStyle.SparseDotted : LineStyle.Dotted,
        axisLabelVisible: true,
        title: `${label} ${o.sz}`,
      });
      this.orders.push({ order: o, line, price });
    }
  }

  private canDrag = false;

  private hit(y: number): OrderLine | null {
    let best: OrderLine | null = null;
    let dist = 6;
    for (const o of this.orders) {
      const c = this.series.priceToCoordinate(o.price);
      if (c == null) continue;
      const d = Math.abs(c - y);
      if (d < dist) {
        dist = d;
        best = o;
      }
    }
    return best;
  }

  private onDown = (e: PointerEvent) => {
    if (!this.canDrag || e.button !== 0 || e.altKey) return;
    const rect = this.el.getBoundingClientRect();
    const hit = this.hit(e.clientY - rect.top);
    if (!hit) return;
    e.preventDefault();
    e.stopPropagation();
    this.drag = hit;
    this.chart.applyOptions({ handleScroll: false, handleScale: false });
  };

  private onMove = (e: PointerEvent) => {
    const rect = this.el.getBoundingClientRect();
    if (!this.drag) {
      if (this.canDrag) this.el.style.cursor = this.hit(e.clientY - rect.top) ? "ns-resize" : "";
      return;
    }
    const p = this.series.coordinateToPrice(e.clientY - rect.top);
    if (p == null) return;
    this.drag.price = p;
    this.drag.line.applyOptions({ price: p });
  };

  private onUp = () => {
    const d = this.drag;
    if (!d) return;
    this.drag = null;
    this.chart.applyOptions({ handleScroll: true, handleScale: true });
    const px = String(d.price);
    this.sig = "";
    void act(t("Order ändern"), () =>
      ipc.modifyOrder(d.order.oid, d.order.isTrigger ? { triggerPx: px } : { px }),
    );
  };
}
