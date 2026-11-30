import { HistogramSeries, LineSeries, type IChartApi, type ISeriesApi, type UTCTimestamp } from "lightweight-charts";
import type { Candle, IndicatorOut, IndicatorSpec } from "../../bindings";
import { ipc } from "../../lib/ipc";
import { T, alpha } from "../../lib/theme";

export const PRESETS: { spec: IndicatorSpec; label: string }[] = [
  { label: "MA 20", spec: { id: "ma20", kind: "ma", period: 20, period2: null, period3: null, mult: null } },
  { label: "MA 50", spec: { id: "ma50", kind: "ma", period: 50, period2: null, period3: null, mult: null } },
  { label: "EMA 21", spec: { id: "ema21", kind: "ema", period: 21, period2: null, period3: null, mult: null } },
  { label: "EMA 200", spec: { id: "ema200", kind: "ema", period: 200, period2: null, period3: null, mult: null } },
  { label: "VWAP", spec: { id: "vwap", kind: "vwap", period: 1, period2: null, period3: null, mult: null } },
  { label: "Bollinger 20/2", spec: { id: "bb", kind: "bb", period: 20, period2: null, period3: null, mult: "2" } },
  { label: "RSI 14", spec: { id: "rsi", kind: "rsi", period: 14, period2: null, period3: null, mult: null } },
  { label: "MACD 12/26/9", spec: { id: "macd", kind: "macd", period: 12, period2: 26, period3: 9, mult: null } },
];

const COLORS = [T.info, T.warning, T.secondary, T.long, T.short, T.muted];

type AnySeries = ISeriesApi<"Line"> | ISeriesApi<"Histogram">;

export class IndicatorLayer {
  private series = new Map<string, AnySeries>();
  private busy = false;
  private queued: { candles: Candle[]; specs: IndicatorSpec[] } | null = null;

  constructor(private chart: IChartApi) {}

  private paneFor(pane: string, specs: IndicatorSpec[]): number {
    if (pane === "price") return 0;
    const extra = ["rsi", "macd"].filter((p) => specs.some((s) => s.kind === p));
    return 1 + extra.indexOf(pane);
  }

  async update(candles: Candle[], specs: IndicatorSpec[]) {
    if (this.busy) {
      this.queued = { candles, specs };
      return;
    }
    this.busy = true;
    try {
      const out = specs.length ? await ipc.computeIndicators(candles.slice(-1500), specs).catch(() => null) : [];
      if (out) this.apply(out, specs);
    } finally {
      this.busy = false;
      const q = this.queued;
      this.queued = null;
      if (q) void this.update(q.candles, q.specs);
    }
  }

  private apply(out: IndicatorOut[], specs: IndicatorSpec[]) {
    const keep = new Set<string>();
    out.forEach((ind, i) => {
      const pane = this.paneFor(ind.pane, specs);
      ind.lines.forEach((line, j) => {
        const key = `${ind.id}:${line.name}`;
        keep.add(key);
        let s = this.series.get(key);
        const isHist = line.name === "Histogramm";
        if (!s) {
          const color = COLORS[(i + j) % COLORS.length]!;
          s = isHist
            ? this.chart.addSeries(HistogramSeries, { priceLineVisible: false, lastValueVisible: false }, pane)
            : this.chart.addSeries(
                LineSeries,
                { color, lineWidth: 1, priceLineVisible: false, lastValueVisible: false, crosshairMarkerVisible: false, title: line.name },
                pane,
              );
          this.series.set(key, s);
        }
        const data = line.points.map(([t, v]) => {
          const value = Number(v);
          return isHist
            ? { time: (t / 1000) as UTCTimestamp, value, color: value >= 0 ? alpha(T.long, 0.5) : alpha(T.short, 0.5) }
            : { time: (t / 1000) as UTCTimestamp, value };
        });
        (s as ISeriesApi<"Line">).setData(data);
      });
    });
    for (const [k, s] of this.series) {
      if (!keep.has(k)) {
        this.chart.removeSeries(s);
        this.series.delete(k);
      }
    }
  }

  clear() {
    for (const s of this.series.values()) this.chart.removeSeries(s);
    this.series.clear();
  }
}
