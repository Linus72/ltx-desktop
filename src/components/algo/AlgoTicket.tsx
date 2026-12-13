import { useState } from "react";
import type { AlgoKind, AlgoOrder, AlgoParams, Side, StopMode } from "../../bindings";
import { ipc } from "../../lib/ipc";
import { act } from "../../lib/actions";
import { t } from "../../lib/i18n";
import { fmtNum, fmtTime } from "../../lib/format";
import { useAlgo } from "../../stores/algo";
import { useSettings } from "../../stores/settings";
import { Button, Checkbox, ConfirmButton, Empty, NumberInput, Segmented } from "../ui";
import { MarketField } from "./MarketField";

const STATUS: Record<AlgoOrder["status"], string> = {
  running: "läuft",
  waiting: "wartet",
  paused: "pausiert",
  restart: "pausiert (Neustart)",
  done: "fertig",
  cancelled: "abgebrochen",
  failed: "fehlgeschlagen",
};

export function AlgoTicket() {
  const stopDefault = useSettings((s) => s.s?.pro.stopMode ?? "exchange");
  const [marketId, setMarketId] = useState("");
  const [side, setSide] = useState<Side>("buy");
  const [kind, setKind] = useState<AlgoKind>("twap");
  const [total, setTotal] = useState("");
  const [limit, setLimit] = useState("");
  const [jitter, setJitter] = useState("10");
  const [minutes, setMinutes] = useState("30");
  const [slices, setSlices] = useState("10");
  const [spread, setSpread] = useState("");
  const [slip, setSlip] = useState("");
  const [visible, setVisible] = useState("");
  const [alo, setAlo] = useState(false);
  const [reduce, setReduce] = useState(false);
  const [sl, setSl] = useState("");
  const [mode, setMode] = useState<StopMode | null>(null);
  const opt = (v: string) => (v.trim() === "" ? null : v);

  const submit = async () => {
    const params: AlgoParams = {
      marketId,
      side,
      kind,
      total,
      limitPx: opt(limit),
      reduceOnly: reduce,
      jitterPct: jitter || "0",
      minutes: Number(minutes) || 0,
      slices: Number(slices) || 0,
      maxSpreadBps: opt(spread),
      slippagePct: opt(slip),
      visible: opt(visible),
      alo,
      sl: reduce ? null : opt(sl),
      stopMode: reduce || !opt(sl) ? null : (mode ?? stopDefault),
    };
    await act(kind === "twap" ? t("TWAP gestartet") : t("Iceberg gestartet"), () => ipc.algoSubmit(params));
  };

  return (
    <div className="flex min-h-0 flex-1 gap-3">
      <div className="flex w-80 shrink-0 flex-col gap-2 overflow-y-auto">
        <Segmented options={[{ id: "twap", label: t("TWAP (lokal)") }, { id: "iceberg", label: "Iceberg" }]} value={kind} onChange={setKind} />
        <MarketField label={t("Markt")} value={marketId} onChange={setMarketId} kinds={["perp", "spot"]} />
        <Segmented options={[{ id: "buy", label: t("Kaufen") }, { id: "sell", label: t("Verkaufen") }]} value={side} onChange={setSide} />
        <NumberInput label={t("Gesamtgröße")} value={total} onChange={setTotal} suffix={t("Basis||base")} />
        {kind === "iceberg" && <NumberInput label={t("Sichtbar")} value={visible} onChange={setVisible} suffix={t("Basis||base")} />}
        <NumberInput label={kind === "iceberg" ? t("Limitpreis") : t("Preisgrenze")} value={limit} onChange={setLimit} placeholder={kind === "twap" ? t("optional") : ""} />
        <NumberInput label={t("Streuung")} value={jitter} onChange={setJitter} suffix="± %" />
        {kind === "twap" && (
          <>
            <div className="grid grid-cols-2 gap-2">
              <NumberInput label={t("Dauer")} value={minutes} onChange={setMinutes} suffix="min" />
              <NumberInput label="Slices" value={slices} onChange={setSlices} />
            </div>
            <NumberInput label={t("Max. Spread")} value={spread} onChange={setSpread} suffix="bps" placeholder={t("aus")} />
            <NumberInput label="Slippage" value={slip} onChange={setSlip} suffix="%" placeholder={t("Standard")} />
          </>
        )}
        {kind === "iceberg" && <Checkbox checked={alo} onChange={setAlo} label={t("Nur Maker (ALO)")} />}
        <Checkbox checked={reduce} onChange={setReduce} label={t("Nur reduzieren")} />
        {!reduce && (
          <>
            <NumberInput label={t("Stop")} value={sl} onChange={setSl} placeholder={t("optional")} />
            {opt(sl) && (
              <Segmented
                options={[
                  { id: "exchange", label: t("Stop an der Börse") },
                  { id: "stealth", label: "Stealth" },
                ]}
                value={mode ?? stopDefault}
                onChange={setMode}
              />
            )}
          </>
        )}
        <p className="text-label text-muted">
          {t("Der Core prüft den Gesamtauftrag vorab und jede Slice einzeln. Mit Stop entsteht nach dem ersten Fill ein Positionsplan.")}
        </p>
        <Button variant={side === "buy" ? "long" : "short"} disabled={!marketId || !total} onClick={submit}>
          {kind === "twap" ? t("TWAP starten") : t("Iceberg starten")}
        </Button>
      </div>
      <AlgoList />
    </div>
  );
}

function AlgoList() {
  const algos = useAlgo((s) => s.s?.algos ?? []);
  const [open, setOpen] = useState<number | null>(null);
  const list = [...algos].reverse();
  if (list.length === 0) return <Empty>{t("Keine Algo-Aufträge")}</Empty>;
  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
      <div className="grid grid-cols-[1.2fr_80px_1.4fr_100px_1.2fr_200px] gap-2 px-2 py-1 text-label text-muted">
        <span>{t("Markt")}</span>
        <span>{t("Art")}</span>
        <span>{t("Fortschritt")}</span>
        <span className="text-right">{t("Ø Preis")}</span>
        <span>Status</span>
        <span />
      </div>
      {list.map((a) => {
        const pct = Math.min(100, (Number(a.filled) / Math.max(Number(a.params.total), 1e-12)) * 100);
        const live = a.status === "running" || a.status === "waiting";
        return (
          <div key={a.id} className="hairline-b">
            <div className="grid grid-cols-[1.2fr_80px_1.4fr_100px_1.2fr_200px] items-center gap-2 px-2 py-1.5 text-data">
              <button className="truncate text-left text-primary" onClick={() => setOpen(open === a.id ? null : a.id)}>
                <span className={a.params.side === "buy" ? "text-long" : "text-short"}>{a.params.side === "buy" ? t("Kauf") : t("Verkauf")}</span> {a.display}
              </button>
              <span className="text-secondary">{a.params.kind === "twap" ? "TWAP" : "Iceberg"}</span>
              <div className="flex flex-col gap-0.5">
                <span className="tnum text-label text-secondary">
                  {fmtNum(a.filled)} / {fmtNum(a.params.total)}
                </span>
                <div className="h-1 rounded-full bg-elevated">
                  <div className="h-1 rounded-full bg-accent" style={{ width: `${pct}%` }} />
                </div>
              </div>
              <span className="text-right tnum">{fmtNum(a.avgPx)}</span>
              <span className={`truncate ${a.status === "restart" || a.status === "failed" ? "text-warning" : "text-secondary"}`} title={a.reason ?? ""}>
                {t(STATUS[a.status])}
                {a.reason && a.status !== "restart" ? `: ${a.reason}` : ""}
                {live && a.status === "running" && a.params.kind === "twap" && a.nextAt > Date.now() ? ` · ${fmtTime(a.nextAt)}` : ""}
              </span>
              <div className="flex justify-end gap-1">
                {live && (
                  <Button variant="ghost" onClick={() => act(t("Pausiert"), () => ipc.algoPause(a.id))}>
                    Pause
                  </Button>
                )}
                {(a.status === "paused" || a.status === "restart") && (
                  <Button variant="outline" onClick={() => act(t("Fortgesetzt"), () => ipc.algoResume(a.id))}>
                    {t("Fortsetzen")}
                  </Button>
                )}
                {(live || a.status === "paused" || a.status === "restart") && (
                  <ConfirmButton onConfirm={() => void act(t("Abgebrochen"), () => ipc.algoCancel(a.id))}>{t("Abbrechen")}</ConfirmButton>
                )}
              </div>
            </div>
            {open === a.id && (
              <div className="flex flex-col gap-0.5 px-4 pb-2 text-label text-muted">
                {a.log
                  .slice()
                  .reverse()
                  .map((l, i) => (
                    <span key={i}>
                      <span className="tnum">{fmtTime(l.time)}</span> {l.text}
                    </span>
                  ))}
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
}
