import { OutcomePositions } from "../components/venue/OutcomePositions";
import { useOutcomePositions } from "../components/venue/useOutcomes";
import { useEffect, useRef, useState } from "react";
import { ConnectPrompt } from "../components/ConnectPrompt";
import { AreaSeries, ColorType, createChart, type IChartApi, type ISeriesApi, type UTCTimestamp } from "lightweight-charts";
import type { PortfolioPeriod } from "../bindings";
import { errorText, ipc } from "../lib/ipc";
import { fmtNum, fmtPct, signClass } from "../lib/format";
import { T, alpha } from "../lib/theme";
import { useAccount } from "../stores/account";
import { BalancesTable, PositionsTable } from "../components/trade/AccountTables";
import { Empty, Row, Segmented } from "../components/ui";
import { t, locale } from "../lib/i18n";

const PERIODS = [
  { id: "day", label: "24h" },
  { id: "week", label: "7T" },
  { id: "month", label: "30T" },
  { id: "allTime", label: "Gesamt||range" },
] as const;
type PeriodId = (typeof PERIODS)[number]["id"];

function Card({ label, value, className = "" }: { label: string; value: React.ReactNode; className?: string }) {
  return (
    <div className="flex flex-1 flex-col gap-1 bg-panel p-3">
      <span className="text-label text-muted">{label}</span>
      <span className={`text-nav font-semibold tnum ${className}`}>{value}</span>
    </div>
  );
}

function HistoryChart({ data, metric }: { data: PortfolioPeriod | undefined; metric: "value" | "pnl" }) {
  const el = useRef<HTMLDivElement>(null);
  const chart = useRef<IChartApi | null>(null);
  const series = useRef<ISeriesApi<"Area"> | null>(null);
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
    series.current = c.addSeries(AreaSeries, {
      lineColor: T.info,
      topColor: alpha(T.info, 0.25),
      bottomColor: alpha(T.info, 0),
      lineWidth: 2,
      priceLineVisible: false,
    });
    chart.current = c;
    return () => c.remove();
  }, []);
  useEffect(() => {
    const pts = (metric === "value" ? data?.accountValue : data?.pnl) ?? [];
    series.current?.setData(pts.map(([t, v]) => ({ time: (t / 1000) as UTCTimestamp, value: Number(v) })));
    chart.current?.timeScale().fitContent();
  }, [data, metric]);
  return <div ref={el} className="h-full w-full" />;
}

export function PortfolioPage() {
  const snap = useAccount((s) => s.snap);
  const [periods, setPeriods] = useState<PortfolioPeriod[]>([]);
  const [period, setPeriod] = useState<PeriodId>("month");
  const [perpOnly, setPerpOnly] = useState(false);
  const [metric, setMetric] = useState<"value" | "pnl">("pnl");
  const [err, setErr] = useState<string | null>(null);
  const user = snap.active?.user;

  useEffect(() => {
    if (!user) return;
    let c = false;
    ipc
      .getPortfolio()
      .then((p) => !c && setPeriods(p))
      .catch((e) => !c && setErr(errorText(e)));
    return () => {
      c = true;
    };
  }, [user]);

  if (!snap.active) return <ConnectPrompt />;
  const sm = snap.summary;
  const key = perpOnly ? `perp${period[0]!.toUpperCase()}${period.slice(1)}` : period;
  const data = periods.find((p) => p.name === key);
  const pnlNow = data?.pnl[data.pnl.length - 1]?.[1] ?? null;
  const fees = snap.fees;

  return (
    <div className="ltx-desk flex h-full min-h-0 flex-col overflow-y-auto">
      <div className="ltx-stack flex">
        <Card label={t("Kontowert gesamt")} value={`$${fmtNum(sm.totalValue, 2)}`} />
        <Card label="Perps" value={`$${fmtNum(sm.perpValue, 2)}`} />
        <Card label="Spot" value={`$${fmtNum(sm.spotValue, 2)}`} />
        <Card label={t("Unrealisierter PnL")} value={fmtNum(sm.unrealizedPnl, 2)} className={signClass(sm.unrealizedPnl)} />
        <Card label={t("Margin-Auslastung")} value={sm.marginUsagePct != null ? fmtPct(sm.marginUsagePct, 2, false) : "–"} />
        <Card label={t("Auszahlbar")} value={`$${fmtNum(sm.withdrawable, 2)}`} />
      </div>
      <div className="ltx-stack flex h-80 shrink-0">
        <div className="flex min-w-0 flex-1 flex-col bg-panel">
          <div className="flex items-center gap-3 px-3 py-2 hairline-b">
            <Segmented
              className="w-64"
              value={period}
              onChange={setPeriod}
              options={PERIODS.map((p) => ({ id: p.id, label: t(p.label) }))}
            />
            <Segmented
              className="w-44"
              value={metric}
              onChange={setMetric}
              options={[
                { id: "pnl", label: "PnL" },
                { id: "value", label: t("Kontowert") },
              ]}
            />
            <Segmented
              className="w-40"
              value={perpOnly ? "perp" : "all"}
              onChange={(v) => setPerpOnly(v === "perp")}
              options={[
                { id: "all", label: t("Gesamt||range") },
                { id: "perp", label: t("Nur Perps") },
              ]}
            />
            <span className={`ml-auto text-nav tnum ${signClass(pnlNow)}`}>PnL {fmtNum(pnlNow, 2)}</span>
          </div>
          <div className="min-h-0 flex-1">
            {err ? <Empty>{err}</Empty> : <HistoryChart data={data} metric={metric} />}
          </div>
        </div>
        <div className="flex w-72 flex-col gap-2 bg-panel p-3">
          <span className="text-data text-primary">{t("Gebührenstufe")}</span>
          {fees ? (
            <>
              <Row label="Perp Taker" value={`${fmtNum(String(Number(fees.taker) * 10000), 2)} bp`} />
              <Row label="Perp Maker" value={`${fmtNum(String(Number(fees.maker) * 10000), 2)} bp`} />
              <Row label="Spot Taker" value={`${fmtNum(String(Number(fees.spotTaker) * 10000), 2)} bp`} />
              <Row label="Spot Maker" value={`${fmtNum(String(Number(fees.spotMaker) * 10000), 2)} bp`} />
              <Row label={t("Volumen 14 Tage")} value={`$${fmtNum(fees.volume14d, 0)}`} />
            </>
          ) : (
            <span className="text-data text-muted">{t("Lade…")}</span>
          )}
          <span className="mt-2 text-data text-primary">Margin</span>
          {snap.margins.map((m) => (
            <Row key={m.dex || "main"} label={m.dex || "Hyperliquid"} value={`$${fmtNum(m.accountValue, 2)} / ${fmtNum(m.marginUsed, 2)}`} />
          ))}
          {data && <Row label={t("Volumen im Zeitraum")} value={`$${fmtNum(data.volume, 0)}`} />}
        </div>
      </div>
      <div className="flex min-h-64 flex-col bg-panel">
        <div className="flex h-8 items-center px-3 text-data hairline-b">{t("Positionen")}</div>
        <PositionsTable />
      </div>
      <div className="flex min-h-48 flex-col bg-panel">
        <div className="flex h-8 items-center px-3 text-data hairline-b">{t("Spot-Guthaben")}</div>
        <BalancesTable />
      </div>
      <OutcomeSection />
    </div>
  );
}

function OutcomeSection() {
  const rows = useOutcomePositions();
  if (rows.length === 0) return null;
  return (
    <div className="flex min-h-32 flex-col bg-panel">
      <div className="flex h-8 items-center px-3 text-data hairline-b">{t("Outcome-Positionen (ohne Hebel, ohne Liquidation)")}</div>
      <OutcomePositions rows={rows} />
    </div>
  );
}
