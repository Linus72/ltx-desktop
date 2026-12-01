import { useEffect, useRef, useState } from "react";
import {
  CandlestickSeries,
  ColorType,
  CrosshairMode,
  HistogramSeries,
  PriceScaleMode,
  createChart,
  createTextWatermark,
  type IChartApi,
  type ITextWatermarkPluginApi,
  type Time,
  type ISeriesApi,
  type UTCTimestamp,
} from "lightweight-charts";
import { ChevronDown, Minus, PenLine, Square, Trash2 } from "lucide-react";
import type { Candle, IndicatorSpec } from "../../bindings";
import { ipc } from "../../lib/ipc";
import { t, locale } from "../../lib/i18n";
import { decimalsOf } from "../../lib/format";
import { useAppearance } from "../../lib/themes";
import { T, alpha } from "../../lib/theme";
import { useTrade } from "../../stores/trade";
import { useMarkets } from "../../stores/markets";
import { useAccount } from "../../stores/account";
import { IndicatorLayer, PRESETS } from "../chart/indicators";
import { TradeLines } from "../chart/tradeLines";
import { Drawings, type Tool } from "../chart/Drawings";
import { Checkbox } from "../ui";

const INTERVAL_MS: Record<string, number> = {
  "1m": 6e4, "3m": 18e4, "5m": 3e5, "15m": 9e5, "30m": 18e5, "1h": 36e5, "2h": 72e5, "4h": 144e5,
  "8h": 288e5, "12h": 432e5, "1d": 864e5, "3d": 2592e5, "1w": 6048e5, "1M": 2592e6,
};

const toBar = (c: Candle) => ({
  time: (c.t / 1000) as UTCTimestamp,
  open: Number(c.o),
  high: Number(c.h),
  low: Number(c.l),
  close: Number(c.c),
});
const toVol = (c: Candle) => ({
  time: (c.t / 1000) as UTCTimestamp,
  value: Number(c.v),
  color: Number(c.c) >= Number(c.o) ? alpha(T.long, 0.35) : alpha(T.short, 0.35),
});

interface Handles {
  chart: IChartApi;
  candles: ISeriesApi<"Candlestick">;
  volume: ISeriesApi<"Histogram">;
  ind: IndicatorLayer;
  lines: TradeLines;
}

const IND_KEY = "chart:indicators";

export function ChartPanel({ marketId }: { marketId: string }) {
  const el = useRef<HTMLDivElement>(null);
  const h = useRef<Handles | null>(null);
  const watermark = useRef<ITextWatermarkPluginApi<Time> | null>(null);
  const display = useMarkets((s) => s.byId[marketId]?.display ?? "");
  const candlesRef = useRef<Candle[]>([]);
  const interval = useTrade((s) => s.interval);
  const setInterval_ = useTrade((s) => s.setInterval);
  const pickPrice = useTrade((s) => s.pickPrice);
  const [intervals, setIntervals] = useState<string[]>([]);
  const pxDecimals = useMarkets((s) => s.byId[marketId]?.pxDecimals ?? 2);
  const [loading, setLoading] = useState(false);
  const [specs, setSpecs] = useState<IndicatorSpec[]>([]);
  const [showVol, setShowVol] = useState(true);
  const [menu, setMenu] = useState(false);
  const [tool, setTool] = useState<Tool>("none");
  const [clearSeq, setClearSeq] = useState(0);
  const [ready, setReady] = useState(false);
  const [logScale, setLogScale] = useState(false);
  const specsRef = useRef(specs);
  specsRef.current = specs;

  useEffect(() => {
    void ipc.getIntervals().then(setIntervals).catch(() => {});
    void ipc.getKv<IndicatorSpec[]>(IND_KEY).then((s) => s && setSpecs(s));
  }, []);

  useEffect(() => {
    if (!el.current) return;
    const chart = createChart(el.current, {
      localization: { locale: locale() },
      autoSize: true,
      layout: {
        background: { type: ColorType.Solid, color: T.panel },
        textColor: T.secondary,
        fontFamily: "JetBrains Mono Variable, ui-monospace, monospace",
        fontSize: 11,
        attributionLogo: false,
        panes: { separatorColor: T.hairline, separatorHoverColor: T.strong },
      },
      grid: { vertLines: { color: T.hairline }, horzLines: { color: T.hairline } },
      rightPriceScale: { borderColor: T.hairline },
      timeScale: { borderColor: T.hairline, timeVisible: true, secondsVisible: false, rightOffset: 6 },
      crosshair: {
        mode: CrosshairMode.Normal,
        vertLine: { color: T.strong, labelBackgroundColor: T.elevated },
        horzLine: { color: T.strong, labelBackgroundColor: T.elevated },
      },
    });
    const candles = chart.addSeries(CandlestickSeries, {
      upColor: T.long,
      downColor: T.short,
      wickUpColor: T.long,
      wickDownColor: T.short,
      borderVisible: false,
    });
    const volume = chart.addSeries(HistogramSeries, {
      priceFormat: { type: "volume" },
      priceScaleId: "vol",
      lastValueVisible: false,
      priceLineVisible: false,
    });
    chart.priceScale("vol").applyOptions({ scaleMargins: { top: 0.82, bottom: 0 } });
    h.current = { chart, candles, volume, ind: new IndicatorLayer(chart), lines: new TradeLines(chart, candles, el.current) };
    watermark.current = createTextWatermark(chart.panes()[0]!, { horzAlign: "center", vertAlign: "center", lines: [] });
    setReady(true);
    void document.fonts.ready.then(() => {
      if (h.current?.chart === chart) chart.applyOptions({ layout: { fontFamily: "JetBrains Mono Variable, ui-monospace, monospace", fontSize: 11 } });
    });
    return () => {
      h.current?.lines.dispose();
      h.current = null;
      setReady(false);
      chart.remove();
    };
  }, []);

  const tick = useTrade((s) => (s.feedMarket === marketId ? s.steps[0] : undefined));
  useEffect(() => {
    const dp = Math.min(tick ? decimalsOf(tick) : pxDecimals, pxDecimals, 6);
    h.current?.candles.applyOptions({ priceFormat: { type: "price", precision: dp, minMove: 1 / 10 ** dp } });
  }, [pxDecimals, tick, ready]);

  useEffect(() => {
    h.current?.chart.priceScale("right").applyOptions({ mode: logScale ? PriceScaleMode.Logarithmic : PriceScaleMode.Normal });
  }, [logScale, ready]);

  useEffect(() => {
    h.current?.volume.applyOptions({ visible: showVol });
  }, [showVol]);

  const themeRev = useAppearance((s) => s.rev);
  useEffect(() => {
    watermark.current?.applyOptions({
      lines: display
        ? [{ text: display, color: alpha(T.primary, 0.05), fontSize: 84, fontStyle: "700", fontFamily: "Inter Variable, sans-serif", lineHeight: 96 }]
        : [],
    });
  }, [display, ready, themeRev]);
  useEffect(() => {
    const x = h.current;
    if (!x) return;
    x.chart.applyOptions({
      layout: { background: { type: ColorType.Solid, color: T.panel }, textColor: T.secondary, panes: { separatorColor: T.hairline, separatorHoverColor: T.strong } },
      grid: { vertLines: { color: T.hairline }, horzLines: { color: T.hairline } },
      rightPriceScale: { borderColor: T.hairline },
      timeScale: { borderColor: T.hairline },
      crosshair: { vertLine: { color: T.strong, labelBackgroundColor: T.elevated }, horzLine: { color: T.strong, labelBackgroundColor: T.elevated } },
    });
    x.candles.applyOptions({ upColor: T.long, downColor: T.short, wickUpColor: T.long, wickDownColor: T.short });
    if (candlesRef.current.length) x.volume.setData(candlesRef.current.map(toVol));
  }, [themeRev, ready]);

  useEffect(() => {
    void ipc.setKv(IND_KEY, specs);
    if (h.current && candlesRef.current.length) void h.current.ind.update(candlesRef.current, specs);
  }, [specs]);

  useEffect(() => {
    if (!marketId) return;
    let cancelled = false;
    const ms = INTERVAL_MS[interval] ?? 6e4;
    const start = Date.now() - ms * 2000;
    const apply = (list: Candle[]) => {
      if (cancelled || !h.current) return;
      candlesRef.current = list;
      h.current.candles.setData(list.map(toBar));
      h.current.volume.setData(list.map(toVol));
      void h.current.ind.update(list, specsRef.current);
    };
    setLoading(true);
    candlesRef.current = [];
    void ipc
      .getCandles(marketId, interval, start, undefined, true)
      .then((c) => c.length && apply(c))
      .catch(() => {})
      .then(() => ipc.getCandles(marketId, interval, start))
      .then((c) => c && apply(c))
      .catch(() => {})
      .finally(() => !cancelled && setLoading(false));
    return () => {
      cancelled = true;
    };
  }, [marketId, interval]);

  useEffect(() => {
    let last = 0;
    return useTrade.subscribe((s, prev) => {
      const c = s.candle;
      if (!c || c === prev.candle || !h.current || s.feedMarket !== marketId) return;
      const list = candlesRef.current;
      const tail = list[list.length - 1];
      if (tail && tail.t === c.t) list[list.length - 1] = c;
      else if (!tail || c.t > tail.t) list.push(c);
      else return;
      try {
        h.current.candles.update(toBar(c));
        h.current.volume.update(toVol(c));
      } catch {
        return;
      }
      const now = Date.now();
      if (specsRef.current.length && now - last > 1000) {
        last = now;
        void h.current.ind.update(list, specsRef.current);
      }
    });
  }, [marketId]);

  useEffect(() => {
    const apply = () => {
      const snap = useAccount.getState().snap;
      h.current?.lines.update(snap, marketId, Boolean(snap.active?.canTrade));
    };
    apply();
    return useAccount.subscribe(apply);
  }, [marketId, ready]);

  const onClick = (e: React.MouseEvent) => {
    if (!e.altKey || !h.current || !el.current) return;
    const y = e.clientY - el.current.getBoundingClientRect().top;
    const p = h.current.candles.coordinateToPrice(y);
    if (p != null) pickPrice(String(p));
  };

  const toggle = (spec: IndicatorSpec) =>
    setSpecs((cur) => (cur.some((s) => s.id === spec.id) ? cur.filter((s) => s.id !== spec.id) : [...cur, spec]));

  const toolBtn = (t: Tool, icon: React.ReactNode, label: string) => (
    <button
      aria-label={label}
      title={label}
      onClick={() => setTool(tool === t ? "none" : t)}
      className={`flex size-6 items-center justify-center rounded-control ${tool === t ? "bg-hover text-accent" : "text-secondary hover:text-primary"}`}
    >
      {icon}
    </button>
  );

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex h-8 shrink-0 items-center gap-0.5 px-2 hairline-b" role="toolbar" aria-label="Chart">
        {intervals.map((i) => (
          <button
            key={i}
            onClick={() => setInterval_(i)}
            className={`h-6 rounded-control px-1.5 text-label tnum ${i === interval ? "bg-hover text-primary" : "text-secondary hover:text-primary"}`}
          >
            {i}
          </button>
        ))}
        <span className="mx-1 h-4 w-px bg-hairline" />
        <div className="relative">
          <button
            onClick={() => setMenu((m) => !m)}
            className="flex h-6 items-center gap-1 rounded-control px-1.5 text-label text-secondary hover:text-primary"
          >
            {t("Indikatoren")}{specs.length ? ` (${specs.length})` : ""} <ChevronDown size={12} />
          </button>
          {menu && (
            <div
              className="absolute left-0 top-7 z-30 flex w-48 flex-col gap-1.5 rounded-panel border border-strong bg-elevated p-2"
              onMouseLeave={() => setMenu(false)}
            >
              <Checkbox checked={showVol} onChange={setShowVol} label={t("Volumen")} />
              {PRESETS.map((p) => (
                <Checkbox key={p.spec.id} checked={specs.some((s) => s.id === p.spec.id)} onChange={() => toggle(p.spec)} label={p.label} />
              ))}
            </div>
          )}
        </div>
        <span className="mx-1 h-4 w-px bg-hairline" />
        {toolBtn("hline", <Minus size={14} strokeWidth={1.75} />, t("Horizontale Linie"))}
        {toolBtn("trend", <PenLine size={14} strokeWidth={1.75} />, t("Trendlinie"))}
        {toolBtn("rect", <Square size={14} strokeWidth={1.75} />, t("Rechteck"))}
        <button
          aria-label={t("Zeichnungen löschen")}
          title={t("Zeichnungen löschen")}
          onClick={() => setClearSeq((n) => n + 1)}
          className="flex size-6 items-center justify-center rounded-control text-secondary hover:text-primary"
        >
          <Trash2 size={14} strokeWidth={1.75} />
        </button>
        <span className="mx-1 h-4 w-px bg-hairline" />
        <button
          onClick={() => setLogScale((v) => !v)}
          aria-pressed={logScale}
          title={t("Logarithmische Preisskala")}
          className={`h-6 rounded-control px-1.5 text-label ${logScale ? "bg-hover text-primary" : "text-secondary hover:text-primary"}`}
        >
          Log
        </button>
        <div className="flex-1" />
        <span className="text-label text-muted">{t("⌥-Klick: Preis übernehmen")}</span>
        {loading && <span className="ml-2 text-label text-muted">{t("Lade…")}</span>}
      </div>
      <div className="relative min-h-0 flex-1" onClick={onClick}>
        <div ref={el} className="absolute inset-0" />
        <Drawings
          chart={ready ? h.current?.chart ?? null : null}
          series={ready ? h.current?.candles ?? null : null}
          marketId={marketId}
          tool={tool}
          onDone={() => setTool("none")}
          clearSeq={clearSeq}
        />
      </div>
    </div>
  );
}
