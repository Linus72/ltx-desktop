import { useEffect, useMemo, useRef, useState } from "react";
import { CoinIcon } from "../components/CoinIcon";
import { ColorType, HistogramSeries, createChart, type IChartApi, type ISeriesApi, type UTCTimestamp } from "lightweight-charts";
import { RefreshCw } from "lucide-react";
import type { FundingPoint, FundingRow } from "../bindings";
import { errorText, ipc } from "../lib/ipc";
import { fmtNum, fmtPct, fmtTime, signClass } from "../lib/format";
import { T, alpha } from "../lib/theme";
import { useMarkets } from "../stores/markets";
import { Button, Empty, Segmented } from "../components/ui";
import { t, locale } from "../lib/i18n";

const DAY = 86_400_000;

function HistoryChart({ points }: { points: FundingPoint[] }) {
  const el = useRef<HTMLDivElement>(null);
  const series = useRef<ISeriesApi<"Histogram"> | null>(null);
  const chart = useRef<IChartApi | null>(null);
  useEffect(() => {
    if (!el.current) return;
    const c = createChart(el.current, {
      localization: { locale: locale() },
      autoSize: true,
      layout: { background: { type: ColorType.Solid, color: T.chart }, textColor: T.secondary, fontFamily: T.mono, fontSize: 11, attributionLogo: false },
      grid: { vertLines: { color: T.hairline }, horzLines: { color: T.hairline } },
      rightPriceScale: { borderColor: T.hairline },
      timeScale: { borderColor: T.hairline, timeVisible: true },
    });
    series.current = c.addSeries(HistogramSeries, { priceFormat: { type: "percent", precision: 2 } });
    chart.current = c;
    return () => c.remove();
  }, []);
  useEffect(() => {
    series.current?.setData(
      points.map((p) => ({
        time: (p.time / 1000) as UTCTimestamp,
        value: Number(p.aprPct),
        color: p.aprPct.startsWith("-") ? alpha(T.short, 0.7) : alpha(T.long, 0.7),
      })),
    );
    chart.current?.timeScale().fitContent();
  }, [points]);
  return <div ref={el} className="h-full w-full" />;
}

export function FundingPage() {
  const byId = useMarkets((s) => s.byId);
  const ctxs = useMarkets((s) => s.ctxs);
  const [rows, setRows] = useState<FundingRow[]>([]);
  const [err, setErr] = useState<string | null>(null);
  const [q, setQ] = useState("");
  const [sel, setSel] = useState<string>("perp:BTC");
  const [days, setDays] = useState<"7" | "30" | "90">("7");
  const [hist, setHist] = useState<FundingPoint[]>([]);
  const [sort, setSort] = useState<"apr" | "name">("apr");

  const load = () =>
    ipc
      .fundingRates()
      .then((r) => {
        setRows(r);
        setErr(null);
      })
      .catch((e) => setErr(errorText(e)));
  useEffect(() => {
    void load();
    const t = setInterval(load, 60_000);
    return () => clearInterval(t);
  }, []);
  useEffect(() => {
    let c = false;
    ipc
      .fundingHistory(sel, Date.now() - Number(days) * DAY)
      .then((h) => !c && setHist(h))
      .catch(() => !c && setHist([]));
    return () => {
      c = true;
    };
  }, [sel, days]);

  const venues = useMemo(() => Array.from(new Set(rows.flatMap((r) => r.venues.map((v) => v.venue)))).sort(), [rows]);
  const view = useMemo(() => {
    const list = rows.filter((r) => !q || (byId[r.marketId]?.display ?? r.coin).toLowerCase().includes(q.toLowerCase()));
    return sort === "name" ? list : [...list].sort((a, b) => Math.abs(Number(b.currentAprPct ?? 0)) - Math.abs(Number(a.currentAprPct ?? 0)));
  }, [rows, q, sort, byId]);

  return (
    <div className="ltx-desk flex h-full min-h-0">
      <div className="flex min-w-0 flex-1 flex-col bg-panel">
        <div className="flex items-center gap-3 px-3 py-2 hairline-b">
          <input
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder={t("Coin filtern")}
            className="h-input w-48 rounded-control border border-hairline bg-elevated px-2 text-input outline-none focus:border-accent"
          />
          <Segmented
            className="w-56"
            value={sort}
            onChange={setSort}
            options={[
              { id: "apr", label: t("Nach Rate") },
              { id: "name", label: t("Nach Name") },
            ]}
          />
          <span className="text-label text-muted">{t("Vorhersagen anderer Venues nur für den ersten Perp-DEX. Fremd-Venues: 8-h-Intervall angenommen.")}</span>
          <Button variant="ghost" className="ml-auto" aria-label={t("Aktualisieren")} onClick={() => void load()}>
            <RefreshCw size={14} strokeWidth={1.75} />
          </Button>
        </div>
        <div className="min-h-0 flex-1 overflow-auto">
          {err ? (
            <Empty>{err}</Empty>
          ) : (
            <table className="w-full text-data">
              <thead className="sticky top-0 bg-panel text-label text-muted">
                <tr className="h-row">
                  <th className="px-3 text-left font-normal">Symbol</th>
                  <th className="px-3 text-right font-normal">{t("Aktuell 1h")}</th>
                  <th className="px-3 text-right font-normal">{t("Annualisiert")}</th>
                  {venues.map((v) => (
                    <th key={v} className="px-3 text-right font-normal">
                      {t("{venue} (p.a.)", { venue: v.replace("Perp", "") })}
                    </th>
                  ))}
                  <th className="px-3 text-right font-normal">{t("Nächste")}</th>
                </tr>
              </thead>
              <tbody>
                {view.map((r) => (
                  <tr
                    key={r.marketId}
                    onClick={() => setSel(r.marketId)}
                    className={`h-row cursor-default hover:bg-hover ${sel === r.marketId ? "bg-hover" : ""}`}
                  >
                    <td className="px-3">
                      <span className="inline-flex items-center gap-1.5">
                        <CoinIcon symbol={byId[r.marketId]?.base ?? r.coin} size={14} />
                        {byId[r.marketId]?.display ?? r.coin}
                      </span>
                    </td>
                    <td className={`px-3 text-right tnum ${signClass(r.current)}`}>
                      {fmtPct(ctxs[r.marketId]?.fundingPct ?? null, 4)}
                    </td>
                    <td className={`px-3 text-right tnum ${signClass(r.currentAprPct)}`}>{fmtPct(r.currentAprPct)}</td>
                    {venues.map((v) => {
                      const vr = r.venues.find((x) => x.venue === v);
                      return (
                        <td key={v} className={`px-3 text-right tnum ${signClass(vr?.aprPct)}`}>
                          {vr ? fmtPct(vr.aprPct) : "–"}
                        </td>
                      );
                    })}
                    <td className="px-3 text-right tnum text-secondary">
                      {r.venues.find((v) => v.venue.startsWith("Hl"))?.nextTime
                        ? fmtTime(r.venues.find((v) => v.venue.startsWith("Hl"))!.nextTime!, false)
                        : "–"}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </div>
      <div className="flex w-[420px] flex-col bg-panel">
        <div className="flex items-center gap-3 px-3 py-2 hairline-b">
          <span className="flex-1 text-data text-primary">{byId[sel]?.display ?? sel} · {t("Verlauf (p.a.)")}</span>
          <Segmented
            className="w-40"
            value={days}
            onChange={setDays}
            options={[
              { id: "7", label: t("7T") },
              { id: "30", label: t("30T") },
              { id: "90", label: t("90T") },
            ]}
          />
        </div>
        <div className="min-h-0 flex-1">{hist.length ? <HistoryChart points={hist} /> : <Empty>{t("Kein Verlauf")}</Empty>}</div>
        <div className="flex flex-col gap-1 p-3 hairline-t text-data">
          <span className="text-muted">{t("Letzter Wert: {value}", { value: hist.length ? `${fmtNum(hist[hist.length - 1]!.rate)} / h` : "–" })}</span>
        </div>
      </div>
    </div>
  );
}
