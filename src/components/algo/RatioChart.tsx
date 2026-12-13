import { useEffect, useRef, useState } from "react";
import { CandlestickSeries, ColorType, createChart, type IChartApi, type ISeriesApi, type UTCTimestamp } from "lightweight-charts";
import type { Candle } from "../../bindings";
import { ipc, errorText } from "../../lib/ipc";
import { T } from "../../lib/theme";
import { t } from "../../lib/i18n";
import { Segmented } from "../ui";

const SPAN: Record<string, number> = { "15m": 9e5, "1h": 36e5, "4h": 144e5, "1d": 864e5 };

const toBar = (c: Candle) => ({
  time: (c.t / 1000) as UTCTimestamp,
  open: Number(c.o),
  high: Number(c.h),
  low: Number(c.l),
  close: Number(c.c),
});

export function RatioChart({ a, b }: { a: string; b: string }) {
  const el = useRef<HTMLDivElement>(null);
  const chart = useRef<IChartApi | null>(null);
  const series = useRef<ISeriesApi<"Candlestick"> | null>(null);
  const [interval, setInterval] = useState("1h");
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    if (!el.current) return;
    const c = createChart(el.current, {
      autoSize: true,
      layout: { background: { type: ColorType.Solid, color: T.chart }, textColor: T.secondary, fontFamily: T.font, fontSize: 11, attributionLogo: false },
      grid: { vertLines: { color: T.hairline }, horzLines: { color: T.hairline } },
      rightPriceScale: { borderColor: T.hairline },
      timeScale: { borderColor: T.hairline, timeVisible: true, secondsVisible: false },
    });
    series.current = c.addSeries(CandlestickSeries, {
      upColor: T.long,
      downColor: T.short,
      wickUpColor: T.long,
      wickDownColor: T.short,
      borderVisible: false,
      priceFormat: { type: "price", precision: 6, minMove: 0.000001 },
    });
    chart.current = c;
    return () => {
      c.remove();
      chart.current = null;
      series.current = null;
    };
  }, []);

  useEffect(() => {
    if (!a || !b || a === b) {
      series.current?.setData([]);
      return;
    }
    let live = true;
    const start = Date.now() - 300 * (SPAN[interval] ?? 36e5);
    ipc
      .pairRatio(a, b, interval, start)
      .then((list) => {
        if (!live) return;
        setErr(null);
        series.current?.setData(list.map(toBar));
        chart.current?.timeScale().fitContent();
      })
      .catch((e) => live && setErr(errorText(e)));
    return () => {
      live = false;
    };
  }, [a, b, interval]);

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2">
      <div className="flex items-center gap-2">
        <span className="text-label text-muted">{t("Verhältnis A/B")}</span>
        <Segmented
          className="ml-auto w-48"
          options={Object.keys(SPAN).map((k) => ({ id: k, label: k }))}
          value={interval}
          onChange={setInterval}
        />
      </div>
      {err && <span className="text-label text-short">{err}</span>}
      <div ref={el} className="min-h-[220px] flex-1 rounded-control" />
    </div>
  );
}
