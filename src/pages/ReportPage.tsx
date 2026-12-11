import { useCallback, useEffect, useState } from "react";
import { RefreshCw } from "lucide-react";
import type { ExecBucket, ExecReport, PortfolioRisk, TaxExport } from "../bindings";
import { Button, Empty, Segmented } from "../components/ui";
import { TextField } from "../components/venue/Field";
import { errorText, ipc } from "../lib/ipc";
import { fmtCompact, fmtDateTime, fmtNum, signClass } from "../lib/format";
import { useMarkets } from "../stores/markets";

type Tab = "exec" | "risk" | "tax";

export function ReportPage() {
  const [tab, setTab] = useState<Tab>("exec");
  return (
    <div className="flex h-full min-h-0 flex-col gap-3 bg-panel p-3 ltx-desk">
      <Segmented
        className="w-[420px]"
        options={[
          { id: "exec", label: "Ausführung" },
          { id: "risk", label: "Portfolio-Risiko" },
          { id: "tax", label: "Steuer-Export" },
        ]}
        value={tab}
        onChange={setTab}
      />
      {tab === "exec" && <ExecTab />}
      {tab === "risk" && <RiskTab />}
      {tab === "tax" && <TaxTab />}
    </div>
  );
}

function thisMonth(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

function Card({ label, value, className = "" }: { label: string; value: string; className?: string }) {
  return (
    <div className="flex min-w-36 flex-col gap-0.5 rounded-control border border-hairline px-3 py-2">
      <span className="text-label text-muted">{label}</span>
      <span className={`text-data tnum ${className}`}>{value}</span>
    </div>
  );
}

function usd(v: string | null | undefined, dp = 2): string {
  return v == null ? "–" : `$${fmtNum(v, dp)}`;
}

function negUsd(v: string): string {
  return v.startsWith("-") ? v.slice(1) : `-${v}`;
}

function ExecTab() {
  const [month, setMonth] = useState(thisMonth());
  const [rep, setRep] = useState<ExecReport | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const byId = useMarkets((s) => s.byId);

  const load = useCallback(async () => {
    setBusy(true);
    try {
      setRep(await ipc.execReport(month));
      setErr(null);
    } catch (e) {
      setErr(errorText(e));
    } finally {
      setBusy(false);
    }
  }, [month]);

  useEffect(() => {
    void load();
  }, [load]);

  const t = rep?.total;
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-auto">
      <div className="flex items-center gap-3">
        <TextField className="w-56" label="Monat" type="month" value={month} onChange={setMonth} />
        <Button variant="ghost" onClick={load} disabled={busy}>
          <RefreshCw size={14} /> Neu laden
        </Button>
        <span className="text-label text-muted">
          Slippage gegen den Mid beim Senden, positiv = schlechter. Stops und Ziele gegen ihren Auslösepreis. Fills ohne LTX-Daten als „Extern“.
        </span>
      </div>
      {err && <p className="text-data text-short">{err}</p>}
      {rep?.fundingError && <p className="text-data text-warning">Funding nicht ladbar: {rep.fundingError}</p>}
      {t && (
        <div className="flex flex-wrap gap-2">
          <Card label="Fills" value={String(t.fills)} />
          <Card label="Volumen" value={usd(t.notional, 0)} />
          <Card label="Gebühren" value={usd(t.fees)} />
          <Card label="Funding" value={usd(t.funding)} className={signClass(t.funding)} />
          <Card label="Slippage" value={usd(t.slipUsd)} className={signClass(negUsd(t.slipUsd))} />
          <Card label="Ø Slippage" value={t.slipBps != null ? `${fmtNum(t.slipBps, 2)} bps` : "–"} />
          <Card label="Maker-Anteil" value={t.makerPct != null ? `${fmtNum(t.makerPct, 1)} %` : "–"} />
          <Card label="Ø Zeit bis Fill" value={t.delayMs != null ? `${fmtNum(String(t.delayMs), 0)} ms` : "–"} />
        </div>
      )}
      {rep && (
        <div className="grid grid-cols-1 gap-3 xl:grid-cols-3">
          <BucketTable title="Nach Markt" rows={rep.byMarket} />
          <BucketTable title="Nach Ordertyp" rows={rep.byKind} />
          <BucketTable title="Nach Tageszeit (Ortszeit)" rows={rep.byHour} />
        </div>
      )}
      {rep && (
        <div className="flex flex-col">
          <div className="flex h-8 items-center px-2 text-data hairline-b">
            Fills im Monat
            {rep.fillsTotal > rep.fills.length && <span className="ml-2 text-label text-muted">die letzten {rep.fills.length} von {rep.fillsTotal}</span>}
          </div>
          {rep.fills.length === 0 ? (
            <Empty>Keine Fills in diesem Monat.</Empty>
          ) : (
            <div className="overflow-auto">
              <div className="grid grid-cols-[140px_1fr_90px_60px_100px_90px_100px_80px_90px_60px_80px_80px] gap-2 px-2 py-1 text-label text-muted hairline-b">
                <span>Zeit</span>
                <span>Markt</span>
                <span>Typ</span>
                <span>Seite</span>
                <span className="text-right">Preis</span>
                <span className="text-right">Größe</span>
                <span className="text-right">Referenz</span>
                <span className="text-right">bps</span>
                <span className="text-right">Slippage</span>
                <span>M/T</span>
                <span className="text-right">Gebühr</span>
                <span className="text-right">Dauer</span>
              </div>
              {rep.fills.map((f) => (
                <div
                  key={`${f.tid}-${f.time}`}
                  className="grid grid-cols-[140px_1fr_90px_60px_100px_90px_100px_80px_90px_60px_80px_80px] items-center gap-2 px-2 py-1 text-data hairline-b"
                >
                  <span className="tnum text-secondary">{fmtDateTime(f.time)}</span>
                  <span className="truncate">{(f.marketId && byId[f.marketId]?.display) || f.coin}</span>
                  <span className="truncate text-secondary">{f.kind}</span>
                  <span className={f.isBuy ? "text-long" : "text-short"}>{f.isBuy ? "Kauf" : "Verkauf"}</span>
                  <span className="text-right tnum">{fmtNum(f.px)}</span>
                  <span className="text-right tnum">{fmtNum(f.sz)}</span>
                  <span className="text-right tnum text-secondary">{fmtNum(f.reference)}</span>
                  <span className={`text-right tnum ${f.slipBps ? signClass(negUsd(f.slipBps)) : ""}`}>{fmtNum(f.slipBps, 2)}</span>
                  <span className="text-right tnum">{usd(f.slipUsd, 4)}</span>
                  <span className="text-secondary">{f.maker ? "Maker" : "Taker"}</span>
                  <span className="text-right tnum">{usd(f.feeUsd, 4)}</span>
                  <span className="text-right tnum text-secondary">{f.delayMs != null ? `${fmtNum(String(f.delayMs), 0)} ms` : "–"}</span>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

function BucketTable({ title, rows }: { title: string; rows: ExecBucket[] }) {
  return (
    <div className="flex min-w-0 flex-col rounded-control border border-hairline">
      <div className="flex h-8 items-center px-2 text-data hairline-b">{title}</div>
      {rows.length === 0 ? (
        <Empty>Keine Daten.</Empty>
      ) : (
        <div className="max-h-80 overflow-auto">
          <div className="grid grid-cols-[1fr_44px_80px_70px_70px_70px_56px_56px] gap-1.5 px-2 py-1 text-label text-muted hairline-b">
            <span></span>
            <span className="text-right">Fills</span>
            <span className="text-right">Volumen</span>
            <span className="text-right">Gebühr</span>
            <span className="text-right">Funding</span>
            <span className="text-right">Slippage</span>
            <span className="text-right">bps</span>
            <span className="text-right">Maker</span>
          </div>
          {rows.map((b) => (
            <div key={b.key} className="grid grid-cols-[1fr_44px_80px_70px_70px_70px_56px_56px] items-center gap-1.5 px-2 py-1 text-data hairline-b">
              <span className="truncate">{b.label}</span>
              <span className="text-right tnum">{b.fills}</span>
              <span className="text-right tnum">{fmtCompact(b.notional, "$")}</span>
              <span className="text-right tnum">{fmtNum(b.fees, 2)}</span>
              <span className={`text-right tnum ${signClass(b.funding)}`}>{fmtNum(b.funding, 2)}</span>
              <span className="text-right tnum">{fmtNum(b.slipUsd, 2)}</span>
              <span className="text-right tnum">{fmtNum(b.slipBps, 1)}</span>
              <span className="text-right tnum">{b.makerPct != null ? `${fmtNum(b.makerPct, 0)}%` : "–"}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

function corrStyle(v: string | null): React.CSSProperties {
  if (v == null) return {};
  const n = Number(v);
  const pct = Math.round(Math.min(1, Math.abs(n)) * 45);
  return { backgroundColor: `color-mix(in srgb, var(${n >= 0 ? "--color-long" : "--color-short"}) ${pct}%, transparent)` };
}

function RiskTab() {
  const [risk, setRisk] = useState<PortfolioRisk | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    setBusy(true);
    try {
      setRisk(await ipc.portfolioRisk());
      setErr(null);
    } catch (e) {
      setErr(errorText(e));
    } finally {
      setBusy(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  if (!risk) return <Empty>{err ?? "Lade Kerzen und rechne Korrelationen…"}</Empty>;
  if (risk.assets.length === 0) return <Empty>Keine offenen Positionen.</Empty>;

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-auto">
      <div className="flex flex-wrap items-center gap-2">
        <Card label="Netto-Exposure" value={usd(risk.netUsd, 0)} className={signClass(risk.netUsd)} />
        <Card label="Brutto-Exposure" value={usd(risk.grossUsd, 0)} />
        <Card label={`Beta-gewichtet (${risk.benchmark})`} value={usd(risk.betaNetUsd, 0)} className={signClass(risk.betaNetUsd)} />
        <Button variant="ghost" onClick={load} disabled={busy}>
          <RefreshCw size={14} /> Neu rechnen
        </Button>
        <span className="text-label text-muted">Log-Renditen aus 1-h-Kerzen über {risk.days} Tage, mindestens 30 gemeinsame Stunden.</span>
      </div>
      {err && <p className="text-data text-short">{err}</p>}
      {risk.missing.length > 0 && <p className="text-data text-warning">Keine Kerzen für: {risk.missing.join(", ")}</p>}
      <div className="flex flex-col rounded-control border border-hairline">
        <div className="grid grid-cols-[1fr_70px_110px_80px_120px_110px] gap-2 px-2 py-1 text-label text-muted hairline-b">
          <span>Position</span>
          <span>Seite</span>
          <span className="text-right">Exposure</span>
          <span className="text-right">Beta</span>
          <span className="text-right">Beta-gewichtet</span>
          <span className="text-right">Risiko bis Stop</span>
        </div>
        {risk.assets.map((a) => (
          <div key={a.marketId} className="grid grid-cols-[1fr_70px_110px_80px_120px_110px] items-center gap-2 px-2 py-1 text-data hairline-b">
            <span className="truncate">{a.display}</span>
            <span className={a.isLong ? "text-long" : "text-short"}>{a.isLong ? "Long" : "Short"}</span>
            <span className="text-right tnum">{usd(a.notional, 0)}</span>
            <span className="text-right tnum">{fmtNum(a.beta, 2)}</span>
            <span className="text-right tnum">{usd(a.betaUsd, 0)}</span>
            <span className="text-right tnum">{usd(a.riskUsd)}</span>
          </div>
        ))}
      </div>
      <div className="flex flex-col rounded-control border border-hairline">
        <div className="flex h-8 items-center px-2 text-data hairline-b">Korrelationsmatrix</div>
        <div className="overflow-auto p-2">
          <table className="border-separate border-spacing-0.5 text-data">
            <thead>
              <tr>
                <th></th>
                {risk.assets.map((a) => (
                  <th key={a.marketId} className="px-2 text-label font-normal text-muted">
                    {a.coin}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {risk.assets.map((a, i) => (
                <tr key={a.marketId}>
                  <th className="pr-2 text-left text-label font-normal text-muted">{a.coin}</th>
                  {risk.matrix[i]?.map((v, j) => (
                    <td key={j} className="h-8 w-16 rounded-control text-center tnum" style={corrStyle(v)}>
                      {v != null ? fmtNum(v, 2) : "–"}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}

function utcDay(s: string): number | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(s);
  return m ? Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3])) : null;
}

function TaxTab() {
  const year = new Date().getUTCFullYear();
  const [from, setFrom] = useState(`${year}-01-01`);
  const [to, setTo] = useState(new Date().toISOString().slice(0, 10));
  const [res, setRes] = useState<TaxExport | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const run = async () => {
    const a = utcDay(from);
    const b = utcDay(to);
    if (a == null || b == null) return setErr("Datum ungültig");
    setBusy(true);
    setErr(null);
    try {
      setRes(await ipc.taxExport(a, b + 86_400_000));
    } catch (e) {
      setErr(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex w-[520px] flex-col gap-2">
      <p className="rounded-control border border-hairline p-2 text-data text-secondary">
        Keine Steuerberatung. Die Datei enthält die Rohdaten von Hyperliquid für das aktive Konto: Fills mit Gebühren und realisiertem PnL,
        Funding-Zahlungen sowie Ein- und Auszahlungen. Zeiten in UTC nach ISO 8601. Formate einzelner Steuer-Programme baut LTX erst nach deren
        Import-Doku.
      </p>
      <div className="flex gap-2">
        <TextField className="flex-1" label="Von (UTC)" type="date" value={from} onChange={setFrom} />
        <TextField className="flex-1" label="Bis (UTC)" type="date" value={to} onChange={setTo} />
      </div>
      <div className="flex gap-2">
        <Button
          variant="ghost"
          onClick={() => {
            setFrom(`${year - 1}-01-01`);
            setTo(`${year - 1}-12-31`);
          }}
        >
          Vorjahr
        </Button>
        <Button
          variant="ghost"
          onClick={() => {
            setFrom(`${year}-01-01`);
            setTo(new Date().toISOString().slice(0, 10));
          }}
        >
          Laufendes Jahr
        </Button>
        <Button variant="primary" className="ml-auto" onClick={run} disabled={busy}>
          {busy ? "Lade Daten…" : "CSV erstellen"}
        </Button>
      </div>
      {err && <p className="text-data text-short">{err}</p>}
      {res && (
        <div className="flex flex-col gap-1 rounded-control border border-hairline p-2 text-data">
          <span className="text-long">Gespeichert: {res.path}</span>
          <span className="text-secondary">
            {res.fills} Fills, {res.fundings} Funding-Zahlungen, {res.transfers} Ein- und Auszahlungen
          </span>
          {res.notes.map((n) => (
            <span key={n} className="text-warning">
              {n}
            </span>
          ))}
        </div>
      )}
    </div>
  );
}
