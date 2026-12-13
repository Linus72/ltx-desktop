import { useEffect, useMemo, useState } from "react";
import { X } from "lucide-react";
import type { ClosePreview, OpenOrder, Position, TpslPreview } from "../../bindings";
import { ipc } from "../../lib/ipc";
import { act } from "../../lib/actions";
import { t } from "../../lib/i18n";
import { fmtNum } from "../../lib/format";
import { useAccount } from "../../stores/account";
import { usePro } from "../../stores/pro";
import { useRisk } from "../../stores/risk";
import { PlanDialog } from "./Automations";
import { useMarkets } from "../../stores/markets";
import { useSettings } from "../../stores/settings";
import { Button, ConfirmButton, Dialog, NumberInput, Row, Segmented } from "../ui";
import { Labeled, Outcome } from "./OrderHelp";
import { TpLevelsEditor, TpLevelsList, rowsFromPosition, tpPayload } from "./TpLevels";

type Dlg = { kind: "close" | "tpsl" | "margin"; p: Position } | null;

const small = "h-6 px-2 text-label";

export function usePositionActions() {
  const [dlg, setDlg] = useState<Dlg>(null);
  const canTrade = useAccount((s) => Boolean(s.snap.active?.canTrade));
  const oneClick = useSettings((s) => s.s?.oneClick ?? false);
  const plans = usePro((x) => x.s?.plans);
  const stopRule = useRisk((x) => Boolean(x.status?.rules.requireStop));
  const [planId, setPlanId] = useState<number | null>(null);
  const render = (p: Position) => {
    if (!canTrade) return null;
    const plan = plans?.find((x) => x.coin === p.coin && x.state !== "closed");
    const stealth = plan?.mode === "stealth" && plan.state === "active" ? plan : undefined;
    const closeNow = () => void act(t("Position schließen"), () => ipc.closePosition(p.marketId, "100"));
    return (
      <div className="flex items-center justify-end gap-1">
        {plan && (
          <Button className={small} variant="outline" title={t("Regeln und Protokoll des Plans")} onClick={() => setPlanId(plan.id)}>
            {t("Plan")}
            {plan.auto || plan.targets.length ? " ⚙" : ""}
          </Button>
        )}
        {stealth && (
          <Button
            className={small}
            variant="outline"
            title={t("Stealth-Stop {stop} als echten Stop an die Börse legen", { stop: stealth.stop ?? "" })}
            onClick={() => void act(t("Stop an die Börse"), () => ipc.proMaterialize(stealth.id))}
          >
            {t("An Börse")}
          </Button>
        )}
        <Button className={small} variant="outline" title={t("Take Profit und Stop Loss für diese Position setzen oder ändern")} onClick={() => setDlg({ kind: "tpsl", p })}>
          TP/SL
        </Button>
        {!p.isCross && (
          <Button
            className={small}
            variant="outline"
            title={t("Margin dieser isolierten Position erhöhen oder verringern. Das verschiebt den Liquidationspreis.")}
            onClick={() => setDlg({ kind: "margin", p })}
          >
            Margin
          </Button>
        )}
        <ConfirmButton
          className={small}
          variant="outline"
          disabled={stopRule}
          title={
            stopRule
              ? t("Stop-Pflicht: Umkehren würde eine Position ohne Stop eröffnen. Schließen und neu mit Stop eröffnen.")
              : t("Schließt die Position und eröffnet sofort eine gleich große in die Gegenrichtung. Aus Long wird Short und umgekehrt.")
          }
          confirmLabel={t("Wirklich umkehren?")}
          onConfirm={() => void act(t("Position umkehren"), () => ipc.reversePosition(p.marketId))}
        >
          {t("Umkehren")}
        </ConfirmButton>
        <span aria-hidden className="mx-1 h-4 w-px bg-strong" />
        <Button className={small} variant="outline" title={t("Ganz oder teilweise schließen, zum Marktpreis oder mit Limit-Order")} onClick={() => setDlg({ kind: "close", p })}>
          {t("Schließen …")}
        </Button>
        {oneClick ? (
          <Button className={small} variant="danger" title={t("Schließt die ganze Position sofort zum Marktpreis.")} onClick={closeNow}>
            {t("Sofort schließen")}
          </Button>
        ) : (
          <ConfirmButton
            className={small}
            variant="danger"
            title={t("Schließt die ganze Position sofort zum Marktpreis. Zum Bestätigen ein zweites Mal klicken.")}
            confirmLabel={t("Wirklich schließen?")}
            onConfirm={closeNow}
          >
            {t("Sofort schließen")}
          </ConfirmButton>
        )}
      </div>
    );
  };
  const openPlan = planId != null ? plans?.find((x) => x.id === planId) : undefined;
  const dialog = (
    <>
      {dlg && <PositionDialog dlg={dlg} onClose={() => setDlg(null)} />}
      {openPlan && <PlanDialog plan={openPlan} onClose={() => setPlanId(null)} />}
    </>
  );
  const openTpsl = canTrade ? (p: Position) => setDlg({ kind: "tpsl", p }) : undefined;
  return { render, dialog, openTpsl };
}

function PositionDialog({ dlg, onClose }: { dlg: NonNullable<Dlg>; onClose: () => void }) {
  const p = dlg.p;
  const market = useMarkets((s) => s.byId[p.marketId]);
  const mark = useMarkets((s) => s.ctxs[p.marketId]?.markPx ?? p.markPx);
  const name = market?.display ?? p.coin;
  const base = market?.base ?? "";
  if (dlg.kind === "close") return <CloseDialog p={p} name={name} base={base} mark={mark} onClose={onClose} />;
  if (dlg.kind === "tpsl") return <TpslDialog p={p} name={name} base={base} mark={mark} onClose={onClose} />;
  return <MarginDialog p={p} name={name} strict={market?.marginRule === "strictIsolated"} onClose={onClose} />;
}

function PositionSummary({ p, base, mark }: { p: Position; base: string; mark: string | null }) {
  return (
    <div className="flex flex-col gap-1 rounded-control bg-panel p-2">
      <Row
        label={t("Position")}
        value={
          <span className={p.isLong ? "text-long" : "text-short"}>
            {p.isLong ? "Long" : "Short"} {fmtNum(p.size)} {base} · {p.leverage}x {p.isCross ? "Cross" : "Isolated"}
          </span>
        }
      />
      <Row label={t("Einstieg")} value={fmtNum(p.entryPx)} />
      <Row label={t("Aktueller Preis")} value={fmtNum(mark)} />
      <Outcome label={t("Offener Gewinn/Verlust")} pnl={p.unrealizedPnl} roe={p.roePct} />
    </div>
  );
}

function CloseDialog({ p, name, base, mark, onClose }: { p: Position; name: string; base: string; mark: string | null; onClose: () => void }) {
  const [mode, setMode] = useState<"market" | "limit">("market");
  const [pct, setPct] = useState("100");
  const [px, setPx] = useState(mark ?? "");
  const [pv, setPv] = useState<ClosePreview | null>(null);
  const [busy, setBusy] = useState(false);
  const limitPx = mode === "limit" ? px || null : null;
  useEffect(() => {
    const h = setTimeout(() => {
      ipc
        .previewClose(p.marketId, pct || "0", limitPx)
        .then(setPv)
        .catch(() => setPv(null));
    }, 120);
    return () => clearTimeout(h);
  }, [p.marketId, pct, limitPx, mark]);
  const errors = pv?.errors ?? [];
  const blocked = busy || !pv || errors.length > 0 || (mode === "limit" && !px);
  const submit = async () => {
    setBusy(true);
    const r = await act(mode === "limit" ? t("Limit-Order zum Schließen") : t("Position schließen"), () => ipc.closePosition(p.marketId, pct, limitPx));
    setBusy(false);
    if (r !== null) onClose();
  };
  return (
    <Dialog title={t("Position schließen · {name}", { name })} onClose={onClose} width={400}>
      <PositionSummary p={p} base={base} mark={mark} />
      <div className="flex flex-col gap-1.5">
        <Segmented
          options={[
            { id: "market", label: t("Zum Marktpreis") },
            { id: "limit", label: t("Mit Limit-Order") },
          ]}
          value={mode}
          onChange={setMode}
        />
        <p className="text-label leading-4 text-muted">
          {mode === "market"
            ? t("Schließt sofort zum besten verfügbaren Preis. Der ausgeführte Preis kann leicht vom angezeigten abweichen.")
            : t("Die Order wartet im Orderbuch, bis der Markt deinen Preis erreicht. Bis dahin bleibt die Position offen, die Order siehst du unter Offene Orders.")}
        </p>
      </div>
      {mode === "limit" && <NumberInput label={t("Limitpreis")} value={px} onChange={setPx} rounded={pv?.px} />}
      <div className="flex flex-col gap-1.5">
        <span className="text-label text-muted">{t("Wie viel schließen?")}</span>
        <div className="grid grid-cols-4 gap-1">
          {["25", "50", "75", "100"].map((v) => (
            <Button key={v} className="h-7" variant={pct === v ? "primary" : "outline"} onClick={() => setPct(v)}>
              {v === "100" ? t("Alles") : `${v} %`}
            </Button>
          ))}
        </div>
        <NumberInput label={t("Anteil")} value={pct} onChange={setPct} suffix="%" />
      </div>
      {pv && errors.length === 0 && (
        <div className="flex flex-col gap-1 rounded-control bg-panel p-2">
          <Row
            className="text-label"
            label={t("Wird geschlossen")}
            value={`${fmtNum(pv.size)} ${base}${pv.notional ? ` · ≈ ${fmtNum(pv.notional, 2)} USDC` : ""}`}
          />
          <Row className="text-label" label={t("Bleibt offen")} value={`${fmtNum(pv.remaining)} ${base}`} />
          <Outcome label={mode === "market" ? t("Geschätzter Gewinn/Verlust") : t("Gewinn/Verlust zum Limitpreis")} pnl={pv.pnl} roe={pv.roe} />
        </div>
      )}
      {errors.map((e) => (
        <p key={e} className="text-label text-warning">
          {e}
        </p>
      ))}
      <p className="text-label leading-4 text-muted">
        {t("Die Order ist reduce-only: Sie kann die Position nur verkleinern, nie vergrößern oder umdrehen. Beträge vor Gebühren, Prozent auf die Margin.")}
      </p>
      <Button variant="primary" disabled={blocked} onClick={() => void submit()}>
        {mode === "limit" ? t("Limit-Order platzieren") : pct === "100" ? t("Ganze Position jetzt schließen") : t("{pct} % jetzt schließen", { pct })}
      </Button>
    </Dialog>
  );
}

function MarginDialog({ p, name, strict, onClose }: { p: Position; name: string; strict: boolean; onClose: () => void }) {
  const [usd, setUsd] = useState("");
  const done = (r: unknown) => r !== null && onClose();
  return (
    <Dialog title={t("Margin anpassen · {name}", { name })} onClose={onClose}>
      <p className="text-label leading-4 text-muted">
        {t("Mehr Margin schiebt den Liquidationspreis weiter weg. Entnehmen setzt USDC frei, bringt ihn aber näher an den aktuellen Preis.")}
      </p>
      <div className="flex flex-col gap-1 rounded-control bg-panel p-2">
        <Row label={t("Aktuelle Margin")} value={`${fmtNum(p.marginUsed, 2)} USDC`} />
        <Row label={<Labeled k="liq" align="start">{t("Liq.-Preis")}</Labeled>} value={<span className="text-warning">{fmtNum(p.liqPx)}</span>} />
      </div>
      <NumberInput label={t("Betrag")} value={usd} onChange={setUsd} suffix="USDC" />
      <div className="grid grid-cols-2 gap-2">
        <Button variant="outline" disabled={!usd} onClick={async () => done(await act("Margin", () => ipc.adjustMargin(p.marketId, usd)))}>
          {t("Hinzufügen")}
        </Button>
        <Button
          variant="outline"
          disabled={!usd || strict}
          title={strict ? t("Bei diesem Markt nicht entnehmbar") : undefined}
          onClick={async () => done(await act("Margin", () => ipc.adjustMargin(p.marketId, `-${usd}`)))}
        >
          {t("Entnehmen")}
        </Button>
      </div>
    </Dialog>
  );
}

function TpslDialog({ p, name, base, mark, onClose }: { p: Position; name: string; base: string; mark: string | null; onClose: () => void }) {
  const [rows, setRows] = useState(() => rowsFromPosition(p));
  const [sl, setSl] = useState(p.sl ?? "");
  const [pv, setPv] = useState<TpslPreview | null>(null);
  const { tp, tps } = useMemo(() => tpPayload(rows), [rows]);
  useEffect(() => {
    const h = setTimeout(() => {
      ipc
        .previewTpsl(p.marketId, tp, sl || null, tps)
        .then(setPv)
        .catch(() => setPv(null));
    }, 120);
    return () => clearTimeout(h);
  }, [p.marketId, tp, tps, sl]);
  const errors = pv?.errors ?? [];
  const multi = rows.length > 1;
  return (
    <Dialog title={`TP/SL · ${name}`} onClose={onClose}>
      <div className="flex flex-col gap-1 rounded-control bg-panel p-2">
        <Row
          label={t("Position")}
          value={
            <span className={p.isLong ? "text-long" : "text-short"}>
              {p.isLong ? "Long" : "Short"} {fmtNum(p.size)} {base} · {p.leverage}x {p.isCross ? "Cross" : "Isolated"}
            </span>
          }
        />
        <Row label={t("Einstieg")} value={fmtNum(p.entryPx)} />
        <Row label={t("Aktueller Preis")} value={fmtNum(mark)} />
        <Row label={<Labeled k="liq" align="start">{t("Liq.-Preis")}</Labeled>} value={<span className="text-warning">{fmtNum(p.liqPx)}</span>} />
      </div>
      <div className="flex flex-col gap-1">
        <TpLevelsEditor rows={rows} onChange={setRows} rounded={pv?.tp} />
        {multi && pv && pv.tpLevels.length > 0 && (
          <div className="flex flex-col gap-1 rounded-control bg-panel p-2">
            <TpLevelsList levels={pv.tpLevels} />
            <Outcome label={t("Gewinn, wenn alle TPs greifen")} pnl={pv.tpPnl} roe={pv.tpRoe} />
          </div>
        )}
        {!multi && <Outcome label={t("Gewinn bei TP")} pnl={tp ? pv?.tpPnl : null} roe={pv?.tpRoe} />}
      </div>
      <div className="flex flex-col gap-1">
        <NumberInput label="Stop Loss" value={sl} onChange={setSl} rounded={pv?.sl} />
        <Outcome label={t("Verlust bei SL")} pnl={sl ? pv?.slPnl : null} roe={pv?.slRoe} />
      </div>
      {pv?.rewardRisk && (
        <Row className="text-label" label={<Labeled k="rr" align="start">{t("Chance zu Risiko")}</Labeled>} value={`1 : ${fmtNum(pv.rewardRisk, 2)}`} />
      )}
      {errors.map((e) => (
        <p key={e} className="text-label text-warning">
          {e}
        </p>
      ))}
      <p className="text-label leading-4 text-muted">
        {multi
          ? t("Liegt direkt bei Hyperliquid. Jeder TP schließt seinen Anteil der jetzigen Position, der Stop-Loss gilt für die ganze Position. Die TP-Größen sind fest und passen sich nicht an, wenn du die Position später änderst. Beträge vor Gebühren, Prozent auf die Margin.")
          : t("Gilt für die gesamte Position und liegt direkt bei Hyperliquid. Leere Felder entfernen TP bzw. SL. Beträge vor Gebühren, Prozent auf die Margin.")}
      </p>
      <Button
        variant="primary"
        disabled={errors.length > 0}
        onClick={async () => {
          const r = await act("TP/SL", () => ipc.setPositionTpsl(p.marketId, tp, sl || null, tps));
          if (r !== null) onClose();
        }}
      >
        {t("Speichern")}
      </Button>
    </Dialog>
  );
}

export function orderActions(o: OpenOrder) {
  return (
    <button
      aria-label={t("Order stornieren")}
      title={t("Stornieren")}
      onClick={() => void act(t("Storno"), () => ipc.cancelOrders([o.oid]))}
      className="text-secondary hover:text-short"
    >
      <X size={14} strokeWidth={1.75} />
    </button>
  );
}

export function CancelAllButton({ marketId }: { marketId?: string }) {
  const count = useAccount((s) => s.snap.openOrders.length);
  const canTrade = useAccount((s) => Boolean(s.snap.active?.canTrade));
  if (!canTrade || count === 0) return null;
  return (
    <div className="flex gap-1 px-2">
      {marketId && (
        <ConfirmButton className={small} variant="outline" onConfirm={() => void act(t("Storno"), () => ipc.cancelAll(marketId))}>
          {t("Markt stornieren")}
        </ConfirmButton>
      )}
      <ConfirmButton className={small} variant="outline" confirmLabel={t("Alle stornieren?")} onConfirm={() => void act(t("Storno"), () => ipc.cancelAll(null))}>
        {t("Alle stornieren")}
      </ConfirmButton>
    </div>
  );
}
