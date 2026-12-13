import { useEffect, useState } from "react";
import type { PairQuote, PairRatio, PairView, StopMode } from "../../bindings";
import { errorText, ipc } from "../../lib/ipc";
import { act } from "../../lib/actions";
import { t } from "../../lib/i18n";
import { fmtNum, signClass } from "../../lib/format";
import { useAlgo } from "../../stores/algo";
import { useSettings } from "../../stores/settings";
import { useRisk } from "../../stores/risk";
import { Button, ConfirmButton, Empty, NumberInput, Row, Segmented } from "../ui";
import { MarketField } from "./MarketField";
import { RatioChart } from "./RatioChart";

export function useDebounced<T>(value: T, ms = 600): T {
  const [v, setV] = useState(value);
  useEffect(() => {
    const t = setTimeout(() => setV(value), ms);
    return () => clearTimeout(t);
  }, [value, ms]);
  return v;
}

export function PairTicket() {
  const stopDefault = useSettings((s) => s.s?.pro.stopMode ?? "exchange");
  const requireStop = useRisk((s) => s.status?.rules.requireStop ?? false);
  const [a, setA] = useState("");
  const [b, setB] = useState("");
  const [longA, setLongA] = useState(true);
  const [notional, setNotional] = useState("1000");
  const [ratio, setRatio] = useState<PairRatio>("notional");
  const [stopA, setStopA] = useState("5");
  const [stopB, setStopB] = useState("5");
  const [mode, setMode] = useState<StopMode | null>(null);
  const [q, setQ] = useState<PairQuote | null>(null);
  const [qErr, setQErr] = useState<string | null>(null);
  const key = useDebounced(`${a}|${b}|${notional}|${ratio}`);

  useEffect(() => {
    const [qa, qb, qn, qr] = key.split("|");
    if (!qa || !qb || qa === qb || !Number(qn)) {
      setQ(null);
      return;
    }
    let live = true;
    ipc
      .pairQuote(qa, qb, qn!, qr as PairRatio)
      .then((r) => live && (setQ(r), setQErr(null)))
      .catch((e) => live && setQErr(errorText(e)));
    return () => {
      live = false;
    };
  }, [key]);

  const opt = (v: string) => (v.trim() === "" ? null : v);
  const missingStop = requireStop && (!opt(stopA) || !opt(stopB));

  return (
    <div className="flex min-h-0 flex-1 gap-3">
      <div className="flex w-80 shrink-0 flex-col gap-2 overflow-y-auto">
        <MarketField label="A" value={a} onChange={setA} kinds={["perp"]} />
        <MarketField label="B" value={b} onChange={setB} kinds={["perp"]} />
        <Segmented
          options={[
            { id: "long", label: "Long A / Short B" },
            { id: "short", label: "Short A / Long B" },
          ]}
          value={longA ? "long" : "short"}
          onChange={(v) => setLongA(v === "long")}
        />
        <NumberInput label="Notional A" value={notional} onChange={setNotional} suffix="USD" />
        <Segmented
          options={[
            { id: "notional", label: t("Gleiches Notional") },
            { id: "beta", label: t("Beta-gewichtet") },
          ]}
          value={ratio}
          onChange={setRatio}
        />
        <div className="grid grid-cols-2 gap-2">
          <NumberInput label="Stop A" value={stopA} onChange={setStopA} suffix="%" />
          <NumberInput label="Stop B" value={stopB} onChange={setStopB} suffix="%" />
        </div>
        <Segmented
          options={[
            { id: "exchange", label: t("Stop an der Börse") },
            { id: "stealth", label: "Stealth" },
          ]}
          value={mode ?? stopDefault}
          onChange={setMode}
        />
        <div className="flex flex-col gap-1 rounded-control bg-elevated p-2 text-data">
          <Row label={t("Preis A / B")} value={`${fmtNum(q?.aPx)} / ${fmtNum(q?.bPx)}`} />
          <Row label={t("Beta (30 T, 1 h)")} value={q?.beta ? t("{beta} · Korr. {corr} · n {n}", { beta: q.beta, corr: q.corr ?? "–", n: q.samples }) : "–"} />
          <Row label={t("Größe A")} value={fmtNum(q?.aSize)} />
          <Row label={t("Größe B")} value={`${fmtNum(q?.bSize)} (${fmtNum(q?.bNotional)} USD)`} />
          {qErr && <span className="text-label text-short">{qErr}</span>}
        </div>
        <p className="text-label text-muted">
          {t("Beide Legs gehen als IOC mit Slippage direkt nacheinander raus, jedes durch die Risikoprüfung. Füllt ein Leg nicht voll, gleicht der Core das andere sofort an.")}
        </p>
        {missingStop && <span className="text-label text-warning">{t("Stop-Pflicht aktiv: Stop für beide Legs nötig")}</span>}
        <Button
          variant="primary"
          disabled={!q?.aSize || !q?.bSize || missingStop}
          onClick={() =>
            act(t("Paar eröffnet"), () =>
              ipc.pairOpen({ kind: "pair", a, b, longA, notional, ratio, stopPctA: opt(stopA), stopPctB: opt(stopB), stopMode: mode ?? stopDefault }),
            )
          }
        >
          {t("Paar eröffnen")}
        </Button>
      </div>
      <div className="flex min-h-0 flex-1 flex-col gap-3">
        <RatioChart a={a} b={b} />
        <PairList kind="pair" />
      </div>
    </div>
  );
}

const STATUS: Record<PairView["pair"]["status"], string> = {
  opening: "wird eröffnet",
  open: "offen",
  closing: "wird geschlossen",
  closed: "geschlossen",
  failed: "nicht eröffnet",
};

export function PairList({ kind }: { kind: "pair" | "carry" }) {
  const pairs = useAlgo((s) => (s.s?.pairs ?? []).filter((p) => p.pair.kind === kind));
  if (pairs.length === 0) return <Empty>{kind === "pair" ? t("Keine Paare") : t("Keine Carry-Positionen")}</Empty>;
  return (
    <div className="flex max-h-[45%] flex-col overflow-y-auto">
      <div className="grid grid-cols-[1.6fr_1fr_1fr_90px_1fr_110px] gap-2 px-2 py-1 text-label text-muted">
        <span>{t("Paar")}</span>
        <span className="text-right">Leg A</span>
        <span className="text-right">Leg B</span>
        <span className="text-right">PnL</span>
        <span>Status</span>
        <span />
      </div>
      {[...pairs].reverse().map((v) => {
        const p = v.pair;
        return (
          <div key={p.id} className="grid grid-cols-[1.6fr_1fr_1fr_90px_1fr_110px] items-center gap-2 px-2 py-1.5 text-data hairline-b">
            <span className="truncate">
              <span className={p.a.isLong ? "text-long" : "text-short"}>{p.a.display}</span>
              {" / "}
              <span className={p.b.isLong ? "text-long" : "text-short"}>{p.b.display}</span>
              {p.beta && <span className="text-label text-muted"> β {p.beta}</span>}
            </span>
            <span className="text-right tnum">
              {fmtNum(p.a.size)} @ {fmtNum(p.a.entry)}
              <span className={`block text-label ${signClass(v.aPnl)}`}>{fmtNum(v.aPnl, 2)}</span>
            </span>
            <span className="text-right tnum">
              {fmtNum(p.b.size)} @ {fmtNum(p.b.entry)}
              <span className={`block text-label ${signClass(v.bPnl)}`}>{fmtNum(v.bPnl, 2)}</span>
            </span>
            <span className={`text-right tnum ${signClass(v.pnl)}`}>{fmtNum(v.pnl, 2)}</span>
            <span className="truncate text-secondary" title={p.note ?? ""}>
              {t(STATUS[p.status])}
              {p.note ? ` · ${p.note}` : ""}
            </span>
            <div className="flex justify-end">
              {p.status === "open" && (
                <ConfirmButton confirmLabel={t("Beide schließen?")} onConfirm={() => void act(t("Paar geschlossen"), () => ipc.pairClose(p.id))}>
                  {t("Schließen")}
                </ConfirmButton>
              )}
            </div>
          </div>
        );
      })}
    </div>
  );
}
