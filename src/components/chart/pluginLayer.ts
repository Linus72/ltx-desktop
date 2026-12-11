import {
  LineSeries,
  createSeriesMarkers,
  type IChartApi,
  type ISeriesApi,
  type ISeriesMarkersPluginApi,
  type LineWidth,
  type SeriesMarker,
  type Time,
  type UTCTimestamp,
} from "lightweight-charts";
import type { PluginLine, PluginMarker } from "../../lib/pluginHost";
import { T } from "../../lib/theme";

const palette = () => [T.info, T.warning, T.accent, T.secondary, T.long, T.short];

export class PluginLayer {
  private series = new Map<string, Map<string, ISeriesApi<"Line">>>();
  private marks = new Map<string, PluginMarker[]>();
  private markerApi: ISeriesMarkersPluginApi<Time> | null = null;

  constructor(
    private readonly chart: IChartApi,
    private readonly candles: ISeriesApi<"Candlestick">,
  ) {}

  setLines(pid: string, lines: PluginLine[], times: Set<number>) {
    const cur = this.series.get(pid) ?? new Map<string, ISeriesApi<"Line">>();
    const keep = new Set<string>();
    const colors = palette();
    lines.forEach((l, i) => {
      keep.add(l.id);
      const color = l.color ?? colors[i % colors.length]!;
      let s = cur.get(l.id);
      if (!s) {
        s = this.chart.addSeries(LineSeries, {
          color,
          lineWidth: l.width as LineWidth,
          priceLineVisible: false,
          lastValueVisible: false,
          crosshairMarkerVisible: false,
          title: l.name,
        });
        cur.set(l.id, s);
      } else {
        s.applyOptions({ color, lineWidth: l.width as LineWidth, title: l.name });
      }
      s.setData(l.points.filter((p) => times.has(p.t)).map((p) => ({ time: (p.t / 1000) as UTCTimestamp, value: p.v })));
    });
    for (const [id, s] of cur) {
      if (keep.has(id)) continue;
      this.chart.removeSeries(s);
      cur.delete(id);
    }
    this.series.set(pid, cur);
  }

  setMarkers(pid: string, markers: PluginMarker[], times: Set<number>) {
    this.marks.set(
      pid,
      markers.filter((m) => times.has(m.t)),
    );
    this.render();
  }

  private render() {
    const all: SeriesMarker<Time>[] = [...this.marks.values()]
      .flat()
      .sort((a, b) => a.t - b.t)
      .map((m) => ({
        time: (m.t / 1000) as UTCTimestamp,
        position: m.position === "below" ? "belowBar" : "aboveBar",
        shape: m.shape,
        color: m.color ?? (m.position === "below" ? T.long : T.short),
        text: m.text,
      }));
    if (!this.markerApi) this.markerApi = createSeriesMarkers(this.candles, all);
    else this.markerApi.setMarkers(all);
  }

  drop(pid: string) {
    const cur = this.series.get(pid);
    cur?.forEach((s) => this.chart.removeSeries(s));
    this.series.delete(pid);
    if (this.marks.delete(pid)) this.render();
  }

  clear() {
    [...this.series.keys(), ...this.marks.keys()].forEach((pid) => this.drop(pid));
  }
}
