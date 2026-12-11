import { useEffect, useMemo, useRef, useState } from "react";
import {
  AreaSeries,
  BarSeries,
  CandlestickSeries,
  ColorType,
  CrosshairMode,
  HistogramSeries,
  LineSeries,
  PriceScaleMode,
  createChart,
  createTextWatermark,
  type AutoscaleInfo,
  type IChartApi,
  type ITextWatermarkPluginApi,
  type Time,
  type ISeriesApi,
  type UTCTimestamp,
} from "lightweight-charts";
import {
  Camera,
  ChartArea,
  ChartCandlestick,
  ChartLine,
  ChartNoAxesColumn,
  ChevronDown,
  Eye,
  EyeOff,
  Magnet,
  Maximize2,
  Minimize2,
  Minus,
  PenLine,
  RotateCcw,
  Ruler,
  Square,
  Trash2,
  Undo2,
} from "lucide-react";
import type { Candle, IndicatorSpec } from "../../bindings";
import { ipc } from "../../lib/ipc";
import { t, locale } from "../../lib/i18n";
import { decimalsOf } from "../../lib/format";
import { useAppearance } from "../../lib/themes";
import { T, alpha } from "../../lib/theme";
import { useTrade } from "../../stores/trade";
import { useMarkets } from "../../stores/markets";
import { useConnection } from "../../stores/connection";
import { useAccount } from "../../stores/account";
import { useChartView } from "../../stores/chart";
import { useNotices } from "../../stores/notices";
import { planFor, usePro } from "../../stores/pro";
import { IndicatorLayer, PRESETS } from "../chart/indicators";
import { TradeLines } from "../chart/tradeLines";
import { Drawings, type Tool } from "../chart/Drawings";
import { Checkbox } from "../ui";
import { PluginLayer } from "../chart/pluginLayer";
import { PluginFrame } from "../plugins/PluginFrame";
import type { PluginBridge } from "../../lib/pluginHost";
import { enabledOf, usePlugins } from "../../stores/plugins";

const INTERVAL_MS: Record<string, number> = {
  "1m": 6e4, "3m": 18e4, "5m": 3e5, "15m": 9e5, "30m": 18e5, "1h": 36e5, "2h": 72e5, "4h": 144e5,
  "8h": 288e5, "12h": 432e5, "1d": 864e5, "3d": 2592e5, "1w": 6048e5, "1M": 2592e6,
};
const FAV = ["1m", "5m", "15m", "1h", "4h", "1d"];

type Style = "candles" | "hollow" | "heikin" | "bars" | "line" | "area";
type Scale = "normal" | "log" | "pct";
interface Prefs {
  style: Style;
  magnet: boolean;
  scale: Scale;
}
const PREFS_KEY = "chart:prefs";
const IND_KEY = "chart:indicators";

const STYLES: { id: Style; label: string; icon: typeof ChartLine }[] = [
  { id: "candles", label: "Kerzen", icon: ChartCandlestick },
  { id: "hollow", label: "Hohle Kerzen", icon: ChartCandlestick },
  { id: "heikin", label: "Heikin Ashi", icon: ChartCandlestick },
  { id: "bars", label: "Balken (OHLC)", icon: ChartNoAxesColumn },
  { id: "line", label: "Linie", icon: ChartLine },
  { id: "area", label: "Fläche", icon: ChartArea },
];

const toBar = (c: Candle) => ({
  time: (c.t / 1000) as UTCTimestamp,
  open: Number(c.o),
  high: Number(c.h),
  low: Number(c.l),
  close: Number(c.c),
});
type Bar = ReturnType<typeof toBar>;
const toVol = (c: Candle) => ({
  time: (c.t / 1000) as UTCTimestamp,
  value: Number(c.v),
  color: Number(c.c) >= Number(c.o) ? alpha(T.long, 0.35) : alpha(T.short, 0.35),
});

function heikin(c: Bar, prev: Bar | null): Bar {
  const close = (c.open + c.high + c.low + c.close) / 4;
  const open = prev ? (prev.open + prev.close) / 2 : (c.open + c.close) / 2;
  return { time: c.time, open, high: Math.max(c.high, open, close), low: Math.min(c.low, open, close), close };
}

interface Handles {
  chart: IChartApi;
  candles: ISeriesApi<"Candlestick">;
  volume: ISeriesApi<"Histogram">;
  alt: ISeriesApi<"Bar"> | ISeriesApi<"Line"> | ISeriesApi<"Area"> | null;
  ha: Bar[];
  ind: IndicatorLayer;
  lines: TradeLines;
  plug: PluginLayer;
}

const own = (s: Style) => s === "bars" || s === "line" || s === "area";

function paint(x: Handles, style: Style) {
  const clear = "rgba(0,0,0,0)";
  if (own(style)) {
    x.candles.applyOptions({
      upColor: clear,
      downColor: clear,
      wickUpColor: clear,
      wickDownColor: clear,
      borderVisible: false,
      lastValueVisible: false,
      priceLineVisible: false,
      autoscaleInfoProvider: () => null,
    });
  } else {
    const hollow = style === "hollow";
    x.candles.applyOptions({
      upColor: hollow ? T.panel : T.long,
      downColor: T.short,
      wickUpColor: T.long,
      wickDownColor: T.short,
      borderVisible: hollow,
      borderUpColor: T.long,
      borderDownColor: T.short,
      lastValueVisible: true,
      priceLineVisible: true,
      autoscaleInfoProvider: (base: () => AutoscaleInfo | null) => base(),
    });
  }
  if (!x.alt) return;
  if (style === "bars") (x.alt as ISeriesApi<"Bar">).applyOptions({ upColor: T.long, downColor: T.short });
  else if (style === "line") (x.alt as ISeriesApi<"Line">).applyOptions({ color: T.accent });
  else (x.alt as ISeriesApi<"Area">).applyOptions({ lineColor: T.accent, topColor: alpha(T.accent, 0.28), bottomColor: alpha(T.accent, 0.02) });
}

function fill(x: Handles, list: Candle[], style: Style) {
  const bars = list.map(toBar);
  if (style === "heikin") {
    const ha: Bar[] = [];
    bars.forEach((b, i) => ha.push(heikin(b, ha[i - 1] ?? null)));
    x.ha = ha;
    x.candles.setData(ha);
  } else x.candles.setData(bars);
  x.volume.setData(list.map(toVol));
  if (x.alt) {
    if (style === "bars") (x.alt as ISeriesApi<"Bar">).setData(bars);
    else (x.alt as ISeriesApi<"Line">).setData(bars.map((b) => ({ time: b.time, value: b.close })));
  }
}

function push(x: Handles, c: Candle, idx: number, style: Style) {
  const b = toBar(c);
  if (style === "heikin") {
    const bar = heikin(b, x.ha[idx - 1] ?? null);
    x.ha[idx] = bar;
    x.candles.update(bar);
  } else x.candles.update(b);
  x.volume.update(toVol(c));
  if (x.alt) {
    if (style === "bars") (x.alt as ISeriesApi<"Bar">).update(b);
    else (x.alt as ISeriesApi<"Line">).update({ time: b.time, value: b.close });
  }
}

function VLineIcon() {
  return (
    <svg width={14} height={14} viewBox="0 0 14 14" fill="none" stroke="currentColor" strokeWidth={1.75} strokeLinecap="round">
      <path d="M7 1.5v11" />
      <path d="M4 4.5h6M4 9.5h6" strokeOpacity={0.35} />
    </svg>
  );
}

function FibIcon() {
  return (
    <svg width={14} height={14} viewBox="0 0 14 14" fill="none" stroke="currentColor" strokeWidth={1.5} strokeLinecap="round">
      <path d="M1.5 2h11M1.5 5.5h11M1.5 8h11M1.5 12h11" />
    </svg>
  );
}

const PLUGIN_CANDLES = 1500;

export function ChartPanel({ marketId }: { marketId: string }) {
  const el = useRef<HTMLDivElement>(null);
  const wrap = useRef<HTMLDivElement>(null);
  const h = useRef<Handles | null>(null);
  const watermark = useRef<ITextWatermarkPluginApi<Time> | null>(null);
  const display = useMarkets((s) => s.byId[marketId]?.display ?? "");
  const candlesRef = useRef<Candle[]>([]);
  const bridges = useRef(new Map<string, PluginBridge>());
  const pluginState = usePlugins((s) => s.state);
  const indPlugins = useMemo(() => enabledOf(pluginState, "indicator"), [pluginState]);
  const interval = useTrade((s) => s.interval);
  const feedRef = useRef({ marketId, interval });
  feedRef.current = { marketId, interval };
  const candleTimes = () => new Set(candlesRef.current.map((c) => c.t));
  const sendCandles = (only?: PluginBridge) => {
    const list = candlesRef.current;
    if (!list.length) return;
    const data = { ...feedRef.current, candles: list.slice(-PLUGIN_CANDLES).map((x) => ({ t: x.t, o: x.o, h: x.h, l: x.l, c: x.c, v: x.v })) };
    (only ? [only] : [...bridges.current.values()]).forEach((b) => b.send("candles", data));
  };
  const setInterval_ = useTrade((s) => s.setInterval);
  const pickPrice = useTrade((s) => s.pickPrice);
  const [intervals, setIntervals] = useState<string[]>([]);
  const pxDecimals = useMarkets((s) => s.byId[marketId]?.pxDecimals ?? 2);
  const known = useMarkets((s) => Boolean(s.byId[marketId]));
  const live = useConnection((s) => s.status === "connected");
  const [loading, setLoading] = useState(false);
  const [specs, setSpecs] = useState<IndicatorSpec[]>([]);
  const [showVol, setShowVol] = useState(true);
  const [open, setOpen] = useState<"int" | "style" | "ind" | null>(null);
  const [tool, setTool] = useState<Tool>("none");
  const [clearSeq, setClearSeq] = useState(0);
  const [undoSeq, setUndoSeq] = useState(0);
  const [hidden, setHidden] = useState(false);
  const [seed, setSeed] = useState<{ x: number; y: number; n: number } | null>(null);
  const [ready, setReady] = useState(false);
  const [prefs, setPrefs] = useState<Prefs>({ style: "candles", magnet: false, scale: "normal" });
  const [prefsLoaded, setPrefsLoaded] = useState(false);
  const max = useChartView((s) => s.max);
  const setMax = useChartView((s) => s.setMax);
  const specsRef = useRef(specs);
  specsRef.current = specs;
  const styleRef = useRef(prefs.style);
  const toolRef = useRef(tool);
  toolRef.current = tool;

  useEffect(() => {
    void ipc.getIntervals().then(setIntervals).catch(() => {});
    void ipc.getKv<IndicatorSpec[]>(IND_KEY).then((s) => s && setSpecs(s));
    void ipc
      .getKv<Partial<Prefs>>(PREFS_KEY)
      .then((p) => p && setPrefs((cur) => ({ ...cur, ...p })))
      .finally(() => setPrefsLoaded(true));
  }, []);

  useEffect(() => {
    if (prefsLoaded) void ipc.setKv(PREFS_KEY, prefs);
  }, [prefs, prefsLoaded]);

  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => {
      if (!(e.target as Element).closest("[data-chart-menu]")) setOpen(null);
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [open]);

  useEffect(() => {
    if (!max) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && toolRef.current === "none") setMax(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [max, setMax]);

  useEffect(() => {
    if (!el.current) return;
    const chart = createChart(el.current, {
      localization: { locale: locale() },
      autoSize: true,
      layout: {
        background: { type: ColorType.Solid, color: T.chart },
        textColor: T.secondary,
        fontFamily: T.mono,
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
    h.current = {
      chart,
      candles,
      volume,
      alt: null,
      ha: [],
      ind: new IndicatorLayer(chart),
      lines: new TradeLines(chart, candles, el.current),
      plug: new PluginLayer(chart, candles),
    };
    watermark.current = createTextWatermark(chart.panes()[0]!, { horzAlign: "center", vertAlign: "center", lines: [] });
    setReady(true);
    void document.fonts.ready.then(() => {
      if (h.current?.chart === chart) chart.applyOptions({ layout: { fontFamily: T.mono, fontSize: 11 } });
    });
    return () => {
      h.current?.lines.dispose();
      h.current = null;
      setReady(false);
      chart.remove();
    };
  }, []);

  const tick = useTrade((s) => (s.feedMarket === marketId ? s.steps[0] : undefined));
  const dp = Math.min(tick ? decimalsOf(tick) : pxDecimals, pxDecimals, 6);

  useEffect(() => {
    const x = h.current;
    if (!x) return;
    if (x.alt) {
      x.chart.removeSeries(x.alt);
      x.alt = null;
    }
    const style = prefs.style;
    if (style === "bars") x.alt = x.chart.addSeries(BarSeries, { thinBars: false });
    else if (style === "line") x.alt = x.chart.addSeries(LineSeries, { lineWidth: 2, crosshairMarkerRadius: 3 });
    else if (style === "area") x.alt = x.chart.addSeries(AreaSeries, { lineWidth: 2 });
    styleRef.current = style;
    paint(x, style);
    if (candlesRef.current.length) fill(x, candlesRef.current, style);
  }, [prefs.style, ready]);

  useEffect(() => {
    const priceFormat = { type: "price" as const, precision: dp, minMove: 1 / 10 ** dp };
    h.current?.candles.applyOptions({ priceFormat });
    h.current?.alt?.applyOptions({ priceFormat });
  }, [dp, ready, prefs.style]);

  useEffect(() => {
    const mode = prefs.scale === "log" ? PriceScaleMode.Logarithmic : prefs.scale === "pct" ? PriceScaleMode.Percentage : PriceScaleMode.Normal;
    h.current?.chart.priceScale("right").applyOptions({ mode });
  }, [prefs.scale, ready]);

  useEffect(() => {
    h.current?.chart.applyOptions({ crosshair: { mode: prefs.magnet ? CrosshairMode.Magnet : CrosshairMode.Normal } });
  }, [prefs.magnet, ready]);

  useEffect(() => {
    h.current?.volume.applyOptions({ visible: showVol });
  }, [showVol]);

  const themeRev = useAppearance((s) => s.rev);
  useEffect(() => {
    watermark.current?.applyOptions({
      lines: display
        ? [{ text: display, color: alpha(T.primary, 0.05), fontSize: 84, fontStyle: "700", fontFamily: T.font, lineHeight: 96 }]
        : [],
    });
  }, [display, ready, themeRev]);
  useEffect(() => {
    const x = h.current;
    if (!x) return;
    x.chart.applyOptions({
      layout: { background: { type: ColorType.Solid, color: T.chart }, textColor: T.secondary, fontFamily: T.mono, panes: { separatorColor: T.hairline, separatorHoverColor: T.strong } },
      grid: { vertLines: { color: T.hairline }, horzLines: { color: T.hairline } },
      rightPriceScale: { borderColor: T.hairline },
      timeScale: { borderColor: T.hairline },
      crosshair: { vertLine: { color: T.strong, labelBackgroundColor: T.elevated }, horzLine: { color: T.strong, labelBackgroundColor: T.elevated } },
    });
    paint(x, styleRef.current);
    if (candlesRef.current.length) x.volume.setData(candlesRef.current.map(toVol));
  }, [themeRev, ready]);

  useEffect(() => {
    void ipc.setKv(IND_KEY, specs);
    if (h.current && candlesRef.current.length) void h.current.ind.update(candlesRef.current, specs);
  }, [specs]);

  useEffect(() => {
    if (!marketId || !known) return;
    let cancelled = false;
    const ms = INTERVAL_MS[interval] ?? 6e4;
    const start = Date.now() - ms * 2000;
    const apply = (list: Candle[]) => {
      if (cancelled || !h.current) return;
      candlesRef.current = list;
      fill(h.current, list, styleRef.current);
      void h.current.ind.update(list, specsRef.current);
      h.current.plug.clear();
      sendCandles();
    };
    setLoading(true);
    candlesRef.current = [];
    h.current?.plug.clear();
    void ipc
      .getCandles(marketId, interval, start, undefined, true)
      .then((c) => c.length && apply(c))
      .catch(() => {})
      .then(() => (live ? ipc.getCandles(marketId, interval, start) : undefined))
      .then((c) => c && apply(c))
      .catch(() => {})
      .finally(() => !cancelled && setLoading(false));
    return () => {
      cancelled = true;
    };
  }, [marketId, interval, known, live]);

  useEffect(() => {
    let last = 0;
    let lastPlug = 0;
    return useTrade.subscribe((s, prev) => {
      const c = s.candle;
      if (!c || c === prev.candle || !h.current || s.feedMarket !== marketId) return;
      const list = candlesRef.current;
      const tail = list[list.length - 1];
      if (tail && tail.t === c.t) list[list.length - 1] = c;
      else if (!tail || c.t > tail.t) list.push(c);
      else return;
      try {
        push(h.current, c, list.length - 1, styleRef.current);
      } catch {
        return;
      }
      const now = Date.now();
      if (specsRef.current.length && now - last > 1000) {
        last = now;
        void h.current.ind.update(list, specsRef.current);
      }
      if (bridges.current.size && now - lastPlug > 1000) {
        lastPlug = now;
        sendCandles();
      }
    });
  }, [marketId]);

  useEffect(() => {
    const apply = () => {
      const snap = useAccount.getState().snap;
      const coin = useMarkets.getState().byId[marketId]?.coin;
      h.current?.lines.update(snap, marketId, Boolean(snap.active?.canTrade), coin ? planFor(coin) : undefined);
    };
    apply();
    const a = useAccount.subscribe(apply);
    const b = usePro.subscribe(apply);
    return () => {
      a();
      b();
    };
  }, [marketId, ready]);

  const onClick = (e: React.MouseEvent) => {
    if (!h.current || !el.current) return;
    const r = el.current.getBoundingClientRect();
    if (e.shiftKey && tool === "none") {
      setSeed({ x: e.clientX - r.left, y: e.clientY - r.top, n: Date.now() });
      setTool("measure");
      return;
    }
    if (!e.altKey) return;
    const p = h.current.candles.coordinateToPrice(e.clientY - r.top);
    if (p != null) pickPrice(String(p));
  };

  const toggle = (spec: IndicatorSpec) =>
    setSpecs((cur) => (cur.some((s) => s.id === spec.id) ? cur.filter((s) => s.id !== spec.id) : [...cur, spec]));
  const setPref = (p: Partial<Prefs>) => setPrefs((cur) => ({ ...cur, ...p }));

  const resetView = () => {
    const x = h.current;
    if (!x) return;
    x.chart.timeScale().resetTimeScale();
    x.chart.priceScale("right").applyOptions({ autoScale: true });
  };

  const screenshot = () => {
    const x = h.current;
    if (!x || !el.current) return;
    const canvas = x.chart.takeScreenshot(true);
    const overlay = wrap.current?.querySelector("svg");
    const png = (async () => {
      if (overlay && overlay.querySelector("line, rect, text")) {
        const copy = overlay.cloneNode(true) as SVGSVGElement;
        copy.setAttribute("xmlns", "http://www.w3.org/2000/svg");
        copy.setAttribute("width", String(overlay.clientWidth));
        copy.setAttribute("height", String(overlay.clientHeight));
        const img = new Image();
        img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(new XMLSerializer().serializeToString(copy))}`;
        await img.decode();
        canvas.getContext("2d")?.drawImage(img, 0, 0, canvas.width, canvas.height);
      }
      const blob = await new Promise<Blob | null>((r) => canvas.toBlob(r, "image/png"));
      if (!blob) throw new Error("png");
      return blob;
    })();
    const notify = useNotices.getState().push;
    navigator.clipboard
      .write([new ClipboardItem({ "image/png": png })])
      .then(() => notify({ level: "success", title: t("Screenshot"), body: t("Chart in die Zwischenablage kopiert") }))
      .catch(() => notify({ level: "error", title: t("Screenshot"), body: t("Kopieren in die Zwischenablage nicht möglich") }));
  };

  const btn = (active: boolean) =>
    `flex size-6 shrink-0 items-center justify-center rounded-control ${active ? "bg-hover text-accent" : "text-secondary hover:bg-hover hover:text-primary"}`;
  const toolBtn = (id: Tool, icon: React.ReactNode, label: string) => (
    <button aria-label={label} title={label} aria-pressed={tool === id} onClick={() => setTool(tool === id ? "none" : id)} className={btn(tool === id)}>
      {icon}
    </button>
  );
  const sep = <span className="mx-1 h-4 w-px shrink-0 bg-hairline" />;
  const favs = intervals.filter((i) => FAV.includes(i));
  const StyleIcon = STYLES.find((s) => s.id === prefs.style)?.icon ?? ChartCandlestick;
  const menuBox = "absolute left-0 top-8 z-30 rounded-panel border border-strong bg-elevated p-1.5 shadow-xl";

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="@container flex h-9 shrink-0 items-center gap-0.5 px-2 hairline-b" role="toolbar" aria-label="Chart">
        <div className="hidden items-center gap-0.5 @min-[680px]:flex">
          {favs.map((i) => (
            <button
              key={i}
              onClick={() => setInterval_(i)}
              className={`h-6 shrink-0 rounded-control px-1.5 text-label tnum ${i === interval ? "bg-hover text-primary" : "text-secondary hover:text-primary"}`}
            >
              {i}
            </button>
          ))}
        </div>
        <div className="relative" data-chart-menu>
          <button
            onClick={() => setOpen(open === "int" ? null : "int")}
            title={t("Zeitintervall")}
            className="flex h-6 shrink-0 items-center gap-0.5 rounded-control px-1 text-label tnum text-secondary hover:text-primary"
          >
            <span className={`rounded-control px-0.5 text-primary ${FAV.includes(interval) ? "@min-[680px]:hidden" : ""}`}>{interval}</span>
            <ChevronDown size={12} />
          </button>
          {open === "int" && (
            <div className={`${menuBox} grid w-52 grid-cols-4 gap-1`}>
              {intervals.map((i) => (
                <button
                  key={i}
                  onClick={() => {
                    setInterval_(i);
                    setOpen(null);
                  }}
                  className={`h-7 rounded-control text-label tnum ${i === interval ? "bg-accent text-accent-on" : "text-secondary hover:bg-hover hover:text-primary"}`}
                >
                  {i}
                </button>
              ))}
            </div>
          )}
        </div>
        {sep}
        <div className="relative" data-chart-menu>
          <button
            onClick={() => setOpen(open === "style" ? null : "style")}
            title={t("Chart-Typ")}
            aria-label={t("Chart-Typ")}
            className="flex h-6 shrink-0 items-center gap-0.5 rounded-control px-1 text-secondary hover:bg-hover hover:text-primary"
          >
            <StyleIcon size={15} strokeWidth={1.75} />
            <ChevronDown size={11} />
          </button>
          {open === "style" && (
            <div className={`${menuBox} flex w-44 flex-col`}>
              {STYLES.map((s) => (
                <button
                  key={s.id}
                  onClick={() => {
                    setPref({ style: s.id });
                    setOpen(null);
                  }}
                  className={`flex h-7 items-center gap-2 rounded-control px-2 text-label ${prefs.style === s.id ? "bg-hover text-primary" : "text-secondary hover:bg-hover hover:text-primary"}`}
                >
                  <s.icon size={14} strokeWidth={1.75} className={prefs.style === s.id ? "text-accent" : ""} />
                  {t(s.label)}
                </button>
              ))}
            </div>
          )}
        </div>
        <div className="relative" data-chart-menu>
          <button
            onClick={() => setOpen(open === "ind" ? null : "ind")}
            className="flex h-6 shrink-0 items-center gap-1 whitespace-nowrap rounded-control px-1.5 text-label text-secondary hover:bg-hover hover:text-primary"
          >
            {t("Indikatoren")}
            {specs.length ? ` (${specs.length})` : ""} <ChevronDown size={12} />
          </button>
          {open === "ind" && (
            <div className={`${menuBox} flex w-48 flex-col gap-1.5 p-2`}>
              <Checkbox checked={showVol} onChange={setShowVol} label={t("Volumen")} />
              {PRESETS.map((p) => (
                <Checkbox key={p.spec.id} checked={specs.some((s) => s.id === p.spec.id)} onChange={() => toggle(p.spec)} label={p.label} />
              ))}
            </div>
          )}
        </div>
        {sep}
        {toolBtn("hline", <Minus size={14} strokeWidth={1.75} />, t("Horizontale Linie"))}
        {toolBtn("vline", <VLineIcon />, t("Vertikale Linie"))}
        {toolBtn("trend", <PenLine size={14} strokeWidth={1.75} />, t("Trendlinie"))}
        {toolBtn("rect", <Square size={14} strokeWidth={1.75} />, t("Rechteck"))}
        {toolBtn("fib", <FibIcon />, t("Fibonacci-Retracement"))}
        {toolBtn("measure", <Ruler size={14} strokeWidth={1.75} />, t("Lineal (⇧-Klick)"))}
        <button
          title={t("Magnet: Fadenkreuz rastet an Kerzen ein")}
          aria-label={t("Magnet")}
          aria-pressed={prefs.magnet}
          onClick={() => setPref({ magnet: !prefs.magnet })}
          className={btn(prefs.magnet)}
        >
          <Magnet size={14} strokeWidth={1.75} />
        </button>
        <button
          title={hidden ? t("Zeichnungen einblenden") : t("Zeichnungen ausblenden")}
          aria-label={hidden ? t("Zeichnungen einblenden") : t("Zeichnungen ausblenden")}
          aria-pressed={hidden}
          onClick={() => setHidden((v) => !v)}
          className={btn(hidden)}
        >
          {hidden ? <EyeOff size={14} strokeWidth={1.75} /> : <Eye size={14} strokeWidth={1.75} />}
        </button>
        <button title={t("Letzte Zeichnung entfernen")} aria-label={t("Letzte Zeichnung entfernen")} onClick={() => setUndoSeq((n) => n + 1)} className={btn(false)}>
          <Undo2 size={14} strokeWidth={1.75} />
        </button>
        <button title={t("Zeichnungen löschen")} aria-label={t("Zeichnungen löschen")} onClick={() => setClearSeq((n) => n + 1)} className={btn(false)}>
          <Trash2 size={14} strokeWidth={1.75} />
        </button>
        {sep}
        {(
          [
            ["log", "Log", t("Logarithmische Preisskala")],
            ["pct", "%", t("Prozent-Skala")],
          ] as const
        ).map(([id, label, title]) => (
          <button
            key={id}
            onClick={() => setPref({ scale: prefs.scale === id ? "normal" : id })}
            aria-pressed={prefs.scale === id}
            title={title}
            className={`h-6 shrink-0 rounded-control px-1.5 text-label ${prefs.scale === id ? "bg-hover text-accent" : "text-secondary hover:text-primary"}`}
          >
            {label}
          </button>
        ))}
        <div className="min-w-2 flex-1" />
        <span className="hidden truncate text-label text-muted @min-[1080px]:inline">{t("⌥-Klick: Preis übernehmen · ⇧-Klick: Lineal")}</span>
        {loading && <span className="ml-2 shrink-0 text-label text-muted">{t("Lade…")}</span>}
        {sep}
        <button title={t("Ansicht zurücksetzen")} aria-label={t("Ansicht zurücksetzen")} onClick={resetView} className={btn(false)}>
          <RotateCcw size={14} strokeWidth={1.75} />
        </button>
        <button title={t("Screenshot in die Zwischenablage")} aria-label={t("Screenshot in die Zwischenablage")} onClick={screenshot} className={btn(false)}>
          <Camera size={14} strokeWidth={1.75} />
        </button>
        <button
          title={max ? t("Vollbild verlassen (Esc)") : t("Chart maximieren")}
          aria-label={max ? t("Vollbild verlassen (Esc)") : t("Chart maximieren")}
          aria-pressed={max}
          onClick={() => setMax(!max)}
          className={btn(max)}
        >
          {max ? <Minimize2 size={14} strokeWidth={1.75} /> : <Maximize2 size={14} strokeWidth={1.75} />}
        </button>
      </div>
      <div ref={wrap} className="relative min-h-0 flex-1" onClick={onClick}>
        <div ref={el} className="absolute inset-0" />
        <Drawings
          chart={ready ? h.current?.chart ?? null : null}
          series={ready ? h.current?.candles ?? null : null}
          marketId={marketId}
          tool={tool}
          onDone={() => setTool("none")}
          clearSeq={clearSeq}
          undoSeq={undoSeq}
          hidden={hidden}
          barMs={INTERVAL_MS[interval] ?? 6e4}
          dp={dp}
          seed={seed}
        />
        {indPlugins.map((p) => (
          <PluginFrame
            key={p.folder}
            info={p}
            hidden
            handlers={{
              lines: (l) => h.current?.plug.setLines(p.folder, l, candleTimes()),
              markers: (m) => h.current?.plug.setMarkers(p.folder, m, candleTimes()),
            }}
            onBridge={(b) => {
              if (b) {
                bridges.current.set(p.folder, b);
                sendCandles(b);
              } else {
                bridges.current.delete(p.folder);
                h.current?.plug.drop(p.folder);
              }
            }}
          />
        ))}
      </div>
    </div>
  );
}
