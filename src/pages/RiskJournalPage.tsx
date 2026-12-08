import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  BaselineSeries,
  CandlestickSeries,
  ColorType,
  createChart,
  LineStyle,
  type IChartApi,
  type ISeriesApi,
  type UTCTimestamp,
} from "lightweight-charts";
import { BookOpen, Camera, Download, FileText, Settings2, ShieldCheck, Tag, X } from "lucide-react";
import type { JournalStats, JournalTrade, TradeSnapshot } from "../bindings";
import { errorText, ipc } from "../lib/ipc";
import { fmtNum } from "../lib/format";
import { T, alpha } from "../lib/theme";
import { useAccount } from "../stores/account";
import { useNotices } from "../stores/notices";
import { useRisk } from "../stores/risk";
import { DayMeters, LockCard } from "../components/risk/RiskGuard";
import { useNav } from "../stores/nav";
import { Button, Dialog, Segmented } from "../components/ui";
import { locale, t } from "../lib/i18n";

type Range = "heute" | "7t" | "30t" | "gesamt";
const RANGES: { id: Range; label: string }[] = [
  { id: "heute", label: "Heute" },
  { id: "7t", label: "7 T" },
  { id: "30t", label: "30 T" },
  { id: "gesamt", label: "Gesamt||range" },
];
const DAYS = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];

const ok = (title: string, body: string) => useNotices.getState().push({ level: "success", title, body });
const fail = (title: string, e: unknown) => useNotices.getState().push({ level: "error", title, body: errorText(e) });

function dt(ms: number) {
  return new Date(ms).toLocaleString(locale(), { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" });
}

function Card({ title, icon: Icon, right, children }: { title: string; icon?: typeof BookOpen; right?: ReactNode; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-3 rounded-panel border border-hairline bg-panel p-4">
      <div className="flex items-center gap-2">
        {Icon && <Icon size={15} strokeWidth={1.75} className="text-accent" />}
        <h3 className="flex-1 text-data font-semibold text-primary">{title}</h3>
        {right}
      </div>
      {children}
    </section>
  );
}

function Tile({ label, value, tone }: { label: string; value: string; tone?: "good" | "bad" }) {
  const c = tone === "good" ? "text-long" : tone === "bad" ? "text-short" : "text-primary";
  return (
    <div className="flex flex-col gap-1 rounded-panel border border-hairline bg-panel px-3 py-2.5">
      <span className="text-label text-muted">{label}</span>
      <span className={`text-nav font-semibold tnum ${c}`}>{value}</span>
    </div>
  );
}

const rStr = (v: string | null | undefined) => (v == null ? "–" : `${Number(v) > 0 ? "+" : ""}${fmtNum(v, 2)} R`);
const tone = (v: string | null | undefined) => (v == null ? undefined : Number(v) > 0 ? "good" : Number(v) < 0 ? "bad" : undefined);

function EquityChart({ stats }: { stats: JournalStats }) {
  const el = useRef<HTMLDivElement>(null);
  const series = useRef<ISeriesApi<"Baseline"> | null>(null);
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
    series.current = c.addSeries(BaselineSeries, {
      baseValue: { type: "price", price: 0 },
      topLineColor: T.long,
      topFillColor1: alpha(T.long, 0.25),
      topFillColor2: alpha(T.long, 0.02),
      bottomLineColor: T.short,
      bottomFillColor1: alpha(T.short, 0.02),
      bottomFillColor2: alpha(T.short, 0.25),
      lineWidth: 2,
      priceLineVisible: false,
      priceFormat: { type: "custom", formatter: (v: number) => `${v.toFixed(2)} R`, minMove: 0.01 },
    });
    chart.current = c;
    return () => c.remove();
  }, []);
  useEffect(() => {
    let last = 0;
    const pts = stats.equity.map((p) => {
      let t = Math.floor(p.time / 1000);
      if (t <= last) t = last + 1;
      last = t;
      return { time: t as UTCTimestamp, value: Number(p.r) };
    });
    series.current?.setData(pts);
    chart.current?.timeScale().fitContent();
  }, [stats]);
  return <div ref={el} className="h-56 w-full" />;
}

function Heatmap({ stats }: { stats: JournalStats }) {
  const max = Math.max(0.5, ...stats.heat.map((c) => Math.abs(Number(c.expR ?? 0))));
  return (
    <div className="overflow-x-auto">
      <div className="grid min-w-[560px] gap-px" style={{ gridTemplateColumns: "32px repeat(12, minmax(0, 1fr))" }}>
        <span />
        {Array.from({ length: 12 }, (_, b) => (
          <span key={b} className="pb-1 text-center text-[10px] text-muted tnum">
            {String(b * 2).padStart(2, "0")}
          </span>
        ))}
        {DAYS.map((d, wi) => (
          <div key={d} className="contents">
            <span className="flex items-center text-label text-muted">{t(d)}</span>
            {stats.heat
              .filter((c) => c.weekday === wi + 1)
              .map((c) => {
                const v = c.expR == null ? null : Number(c.expR);
                const a = v == null ? 0 : Math.min(1, Math.abs(v) / max) * 0.6 + 0.1;
                const bg = v == null ? T.elevated : alpha(v >= 0 ? T.long : T.short, a);
                return (
                  <div
                    key={c.block}
                    title={t("{day} {from}–{to} Uhr: {count} Trades", { day: t(d), from: String(c.block * 2).padStart(2, "0"), to: String(c.block * 2 + 2).padStart(2, "0"), count: c.count })}
                    className="flex h-9 flex-col items-center justify-center rounded-[3px] text-[10px] leading-3 tnum"
                    style={{ background: bg }}
                  >
                    <span className="text-primary">{v == null ? "–" : `${v > 0 ? "+" : ""}${v.toFixed(2)}`}</span>
                    {c.count > 0 && <span className="text-muted">{c.count}</span>}
                  </div>
                );
              })}
          </div>
        ))}
      </div>
      <p className="pt-2 text-label text-muted">{t("Erwartungswert in R je Wochentag und 2-Stunden-Block der Eröffnung (Ortszeit), kleine Zahl = Anzahl Trades.")}</p>
    </div>
  );
}

function SnapshotChart({ snap }: { snap: TradeSnapshot }) {
  const el = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!el.current) return;
    const c = createChart(el.current, {
      autoSize: true,
      layout: { background: { type: ColorType.Solid, color: T.chart }, textColor: T.secondary, fontFamily: T.mono, fontSize: 11, attributionLogo: false },
      grid: { vertLines: { color: T.hairline }, horzLines: { color: T.hairline } },
      rightPriceScale: { borderColor: T.hairline },
      timeScale: { borderColor: T.hairline, timeVisible: true },
    });
    const s = c.addSeries(CandlestickSeries, {
      upColor: T.long,
      downColor: T.short,
      borderVisible: false,
      wickUpColor: T.long,
      wickDownColor: T.short,
      priceLineVisible: false,
    });
    s.setData(snap.candles.map((k) => ({ time: (k.t / 1000) as UTCTimestamp, open: Number(k.o), high: Number(k.h), low: Number(k.l), close: Number(k.c) })));
    const line = (px: string | null, color: string, title: string, style = LineStyle.Solid) =>
      px && s.createPriceLine({ price: Number(px), color, title, lineWidth: 1, lineStyle: style, axisLabelVisible: true });
    line(snap.entry, T.info, t("Einstieg"));
    line(snap.stop, T.short, "Stop", LineStyle.Dashed);
    line(snap.target, T.long, t("Ziel"), LineStyle.Dashed);
    line(snap.exit, T.warning, t("Ausstieg"));
    c.timeScale().fitContent();
    return () => c.remove();
  }, [snap]);
  return <div ref={el} className="h-72 w-full" />;
}

function SnapshotDialog({ trade, onClose }: { trade: JournalTrade; onClose: () => void }) {
  const [exit, setExit] = useState(trade.hasExitSnap);
  const [snap, setSnap] = useState<TradeSnapshot | null>(null);
  useEffect(() => {
    void ipc.journalSnapshot(trade.id, exit).then(setSnap);
  }, [trade.id, exit]);
  return (
    <Dialog title={`${trade.coin} ${trade.isLong ? "Long" : "Short"} · ${dt(trade.openedAt)}`} onClose={onClose} width={760}>
      <div className="flex flex-col gap-3">
        <Segmented
          className="w-64"
          value={exit ? "exit" : "entry"}
          onChange={(v) => setExit(v === "exit")}
          options={[
            { id: "entry", label: t("Einstieg"), disabled: !trade.hasEntrySnap },
            { id: "exit", label: t("Ausstieg"), disabled: !trade.hasExitSnap },
          ]}
        />
        {snap ? <SnapshotChart snap={snap} /> : <div className="flex h-72 items-center justify-center text-data text-muted">{t("Kein Schnappschuss")}</div>}
        {snap && <span className="text-label text-muted">{t("Intervall {interval} · blau Einstieg, rot Stop, grün Ziel, gelb Ausstieg", { interval: snap.interval })}</span>}
      </div>
    </Dialog>
  );
}

function TradeRow({ t: trade, setups, onSnap }: { t: JournalTrade; setups: string[]; onSnap: () => void }) {
  const [note, setNote] = useState(trade.note);
  useEffect(() => setNote(trade.note), [trade.note]);
  const save = (setup: string | null, n: string) => void ipc.journalUpdate(trade.id, setup, n).catch((e) => fail("Journal", e));
  const dur = trade.closedAt ? Math.round((trade.closedAt - trade.openedAt) / 60000) : null;
  return (
    <tr className="hairline-b align-top">
      <td className="py-1.5 pr-2 text-label text-secondary tnum">{dt(trade.openedAt)}</td>
      <td className="py-1.5 pr-2 text-data text-primary">
        {trade.coin} <span className={trade.isLong ? "text-long" : "text-short"}>{trade.isLong ? "Long" : "Short"}</span>
        {trade.tilt.length > 0 && (
          <span title={trade.tilt.map((x) => t(x)).join(", ")} className="ml-1 rounded-control bg-warning/15 px-1 text-[10px] text-warning">
            Tilt
          </span>
        )}
      </td>
      <td className="py-1.5 pr-2 text-right text-data tnum">{fmtNum(trade.entryPx)}</td>
      <td className="py-1.5 pr-2 text-right text-data tnum">{trade.open ? t("offen") : fmtNum(trade.exitPx)}</td>
      <td className={`py-1.5 pr-2 text-right text-data tnum ${tone(trade.pnlUsd) === "good" ? "text-long" : tone(trade.pnlUsd) === "bad" ? "text-short" : ""}`}>
        {trade.pnlUsd == null ? "–" : fmtNum(trade.pnlUsd, 2)}
      </td>
      <td className="py-1.5 pr-2 text-right text-data tnum">{rStr(trade.r)}</td>
      <td className="py-1.5 pr-2 text-right text-label text-muted tnum" title={t("Gebühren {fees} · Funding {funding}", { fees: fmtNum(trade.fees, 4), funding: fmtNum(trade.funding, 4) })}>
        {dur == null ? "–" : dur >= 60 ? `${Math.floor(dur / 60)}h ${dur % 60}m` : `${dur}m`}
      </td>
      <td className="py-1.5 pr-2 text-right text-label tnum">
        <span className="text-short">{fmtNum(trade.maeUsd, 2)}</span> / <span className="text-long">{fmtNum(trade.mfeUsd, 2)}</span>
      </td>
      <td className="py-1.5 pr-2 text-label text-secondary">{trade.exitReason != null ? t(trade.exitReason) : "–"}</td>
      <td className="py-1.5 pr-2">
        <select
          value={trade.setup ?? ""}
          onChange={(e) => save(e.target.value || null, note)}
          className="h-6 max-w-32 rounded-control border border-hairline bg-elevated px-1 text-label text-primary outline-none"
          aria-label={t("Setup-Tag")}
        >
          <option value="">–</option>
          {setups.map((s) => (
            <option key={s}>{s}</option>
          ))}
        </select>
      </td>
      <td className="py-1.5 pr-2">
        <input
          value={note}
          onChange={(e) => setNote(e.target.value)}
          onBlur={() => note !== trade.note && save(trade.setup, note)}
          placeholder={t("Notiz")}
          className="h-6 w-full min-w-28 rounded-control border border-transparent bg-transparent px-1 text-label text-primary outline-none placeholder:text-muted focus:border-hairline"
        />
      </td>
      <td className="py-1.5">
        <button disabled={!trade.hasEntrySnap && !trade.hasExitSnap} onClick={onSnap} title={t("Chart-Schnappschuss")} className="text-secondary enabled:hover:text-primary disabled:opacity-30">
          <Camera size={14} />
        </button>
      </td>
    </tr>
  );
}

function SetupTags({ setups }: { setups: string[] }) {
  const [name, setName] = useState("");
  const [edit, setEdit] = useState<{ old: string; next: string } | null>(null);
  const reload = () => void useRisk.getState().loadSetups();
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap gap-1.5">
        {setups.map((s) =>
          edit?.old === s ? (
            <input
              key={s}
              autoFocus
              value={edit.next}
              onChange={(e) => setEdit({ old: s, next: e.target.value })}
              onKeyDown={(e) => {
                if (e.key === "Enter") void ipc.journalSetupRename(s, edit.next.trim() || null).then(reload).then(() => setEdit(null));
                if (e.key === "Escape") setEdit(null);
              }}
              className="h-6 w-32 rounded-full border border-accent bg-elevated px-2 text-label text-primary outline-none"
            />
          ) : (
            <span key={s} className="flex items-center gap-1 rounded-full border border-hairline bg-elevated px-2 py-0.5 text-label text-primary">
              <button onClick={() => setEdit({ old: s, next: s })} title={t("Umbenennen")}>
                {s}
              </button>
              <button onClick={() => void ipc.journalSetupRename(s, null).then(reload)} title={t("Tag löschen")} className="text-muted hover:text-short">
                <X size={11} />
              </button>
            </span>
          ),
        )}
      </div>
      <div className="flex gap-2">
        <input
          value={name}
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && name.trim() && void ipc.journalSetupAdd(name).then(reload).then(() => setName(""))}
          placeholder={t("Neuer Setup-Tag")}
          className="h-input w-48 rounded-control border border-hairline bg-elevated px-2 text-data text-primary outline-none placeholder:text-muted focus:border-accent"
        />
        <Button variant="outline" disabled={!name.trim()} onClick={() => void ipc.journalSetupAdd(name).then(reload).then(() => setName(""))}>
          <Tag size={13} /> {t("Anlegen")}
        </Button>
      </div>
    </div>
  );
}

export function RiskJournalPage() {
  const status = useRisk((s) => s.status);
  const setups = useRisk((s) => s.setups);
  const rev = useRisk((s) => s.journalRev);
  const user = useAccount((s) => s.snap.active?.user);
  const goSettings = useNav((s) => s.goSettings);
  const [range, setRange] = useState<Range>("30t");
  const [stats, setStats] = useState<JournalStats | null>(null);
  const [trades, setTrades] = useState<JournalTrade[]>([]);
  const [snapOf, setSnapOf] = useState<JournalTrade | null>(null);

  useEffect(() => {
    let c = false;
    void Promise.all([ipc.journalStats(range), ipc.journalTrades(range)]).then(([s, t]) => {
      if (!c) {
        setStats(s);
        setTrades(t);
      }
    });
    return () => {
      c = true;
    };
  }, [range, rev, user]);

  const exportAs = (format: "csv" | "md") =>
    void ipc
      .journalExport(range, format)
      .then((p) => ok(t("Export"), t("Gespeichert: {path}", { path: p })))
      .catch((e) => fail(t("Export"), e));

  const basis = useMemo(() => {
    if (!stats) return "";
    const from = stats.from > 0 ? dt(stats.from) : t("Beginn");
    return t("Datenbasis: {count} geschlossene Trades ({withR} mit R), {from} bis {to}", { count: stats.count, withR: stats.withR, from, to: dt(stats.to) });
  }, [stats]);
  const closed = trades;

  return (
    <div className="h-full min-h-0 overflow-y-auto">
      <div className="mx-auto flex max-w-[1500px] flex-col gap-4 p-4">
        <Card
          title="Status"
          icon={ShieldCheck}
          right={
            <div className="flex items-center gap-3">
              {status && <span className="text-label text-muted">{t("Handelstag {day}", { day: status.dayKey })}</span>}
              <Button variant="ghost" onClick={() => goSettings("riskrules")}>
                <Settings2 size={13} /> {t("Regeln")}
              </Button>
            </div>
          }
        >
          {!user && <span className="text-data text-muted">{t("Kein Konto verbunden. Regeln gelten für jedes Konto.")}</span>}
          <div className="grid gap-4 md:grid-cols-[minmax(260px,360px)_1fr]">
            {status && <LockCard status={status} large />}
            {status && user && <DayMeters status={status} />}
          </div>
        </Card>
        <div className="flex min-w-0 flex-col gap-4">
          <div className="flex flex-wrap items-center gap-3">
            <Segmented className="w-72" value={range} onChange={setRange} options={RANGES.map((r) => ({ id: r.id, label: t(r.label) }))} />
            <span className="flex-1 text-label text-muted">{basis}</span>
            <Button variant="outline" onClick={() => exportAs("csv")}>
              <Download size={13} /> CSV
            </Button>
            <Button variant="outline" onClick={() => exportAs("md")}>
              <Download size={13} /> Markdown
            </Button>
            <Button
              variant="outline"
              onClick={() =>
                void ipc
                  .journalReport()
                  .then((p) => ok(t("Sitzungsbericht"), t("Gespeichert: {path}", { path: p })))
                  .catch((e) => fail(t("Sitzungsbericht"), e))
              }
            >
              <FileText size={13} /> {t("Sitzungsbericht")}
            </Button>
          </div>
          {stats && (
            <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 xl:grid-cols-6">
              <Tile label="Trades" value={String(stats.count)} />
              <Tile label={t("Trefferquote")} value={stats.count ? `${fmtNum(String(Number(stats.winRate) * 100), 1)} %` : "–"} />
              <Tile label={t("Ø Gewinn")} value={rStr(stats.avgWinR)} tone="good" />
              <Tile label={t("Ø Verlust")} value={rStr(stats.avgLossR)} tone="bad" />
              <Tile label={t("Erwartungswert")} value={rStr(stats.expectancyR)} tone={tone(stats.expectancyR)} />
              <Tile label={t("Max. Drawdown")} value={`${fmtNum(stats.maxDdR, 2)} R`} tone={Number(stats.maxDdR) > 0 ? "bad" : undefined} />
            </div>
          )}
          {stats && (
            <Card
              title={t("Kapitalkurve in R")}
              right={
                <span className="text-label text-muted tnum">
                  {t("Summe {total} · {usd} USD · {withR} Trades mit R", { total: rStr(stats.totalR), usd: fmtNum(stats.totalUsd, 2), withR: stats.withR })}
                </span>
              }
            >
              {stats.equity.length ? <EquityChart stats={stats} /> : <div className="flex h-56 items-center justify-center text-data text-muted">{t("Noch keine Trades mit R in diesem Zeitraum")}</div>}
            </Card>
          )}
          {stats && (
            <Card title={t("Erwartungswert nach Uhrzeit und Wochentag")} right={<span className="text-label text-muted">{t("{count} Trades", { count: stats.count })}</span>}>
              <Heatmap stats={stats} />
            </Card>
          )}
          {stats && (
            <Card title={t("Nach Setup")} icon={Tag} right={<span className="text-label text-muted">{t("{count} Trades", { count: stats.count })}</span>}>
              {stats.setups.length ? (
                <table className="w-full text-data">
                  <thead>
                    <tr className="text-left text-label text-muted hairline-b">
                      <th className="pb-1.5 font-normal">Setup</th>
                      <th className="pb-1.5 text-right font-normal">Trades</th>
                      <th className="pb-1.5 text-right font-normal">{t("Treffer")}</th>
                      <th className="pb-1.5 text-right font-normal">{t("Erwartungswert")}</th>
                      <th className="pb-1.5 text-right font-normal">{t("Summe R")}</th>
                      <th className="pb-1.5 text-right font-normal">USD</th>
                    </tr>
                  </thead>
                  <tbody>
                    {stats.setups.map((r) => (
                      <tr key={r.setup} className="hairline-b">
                        <td className="py-1.5 text-primary">{r.setup === "Ohne Tag" ? t("Ohne Tag") : r.setup}</td>
                        <td className="py-1.5 text-right tnum">{r.count}</td>
                        <td className="py-1.5 text-right tnum">{fmtNum(String(Number(r.winRate) * 100), 1)} %</td>
                        <td className={`py-1.5 text-right tnum ${tone(r.expR) === "good" ? "text-long" : tone(r.expR) === "bad" ? "text-short" : ""}`}>{rStr(r.expR)}</td>
                        <td className="py-1.5 text-right tnum">{fmtNum(r.totalR, 2)}</td>
                        <td className="py-1.5 text-right tnum">{fmtNum(r.totalUsd, 2)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              ) : (
                <span className="text-data text-muted">{t("Keine geschlossenen Trades im Zeitraum")}</span>
              )}
              <SetupTags setups={setups} />
            </Card>
          )}
          <Card title="Trades" icon={BookOpen} right={<span className="text-label text-muted">{t("{count} im Zeitraum, offene immer sichtbar", { count: closed.length })}</span>}>
            {closed.length ? (
              <div className="overflow-x-auto">
                <table className="w-full min-w-[980px]">
                  <thead>
                    <tr className="text-left text-label text-muted hairline-b">
                      <th className="pb-1.5 font-normal">{t("Eröffnet")}</th>
                      <th className="pb-1.5 font-normal">{t("Markt")}</th>
                      <th className="pb-1.5 text-right font-normal">{t("Einstieg")}</th>
                      <th className="pb-1.5 text-right font-normal">{t("Ausstieg")}</th>
                      <th className="pb-1.5 text-right font-normal">USD</th>
                      <th className="pb-1.5 text-right font-normal">R</th>
                      <th className="pb-1.5 text-right font-normal">{t("Dauer")}</th>
                      <th className="pb-1.5 text-right font-normal">MAE / MFE</th>
                      <th className="pb-1.5 font-normal">{t("Grund")}</th>
                      <th className="pb-1.5 font-normal">Setup</th>
                      <th className="pb-1.5 font-normal">{t("Notiz")}</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {closed.map((t) => (
                      <TradeRow key={t.id} t={t} setups={setups} onSnap={() => setSnapOf(t)} />
                    ))}
                  </tbody>
                </table>
              </div>
            ) : (
              <span className="text-data text-muted">{t("Noch keine Trades. Jeder Perp-Trade erscheint hier automatisch.")}</span>
            )}
          </Card>
        </div>
      </div>
      {snapOf && <SnapshotDialog trade={snapOf} onClose={() => setSnapOf(null)} />}
    </div>
  );
}
