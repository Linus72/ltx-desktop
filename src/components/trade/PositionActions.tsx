import { useEffect, useMemo, useState } from "react";
import { X } from "lucide-react";
import type { OpenOrder, Position, TpslPreview } from "../../bindings";
import { ipc } from "../../lib/ipc";
import { act } from "../../lib/actions";
import { t } from "../../lib/i18n";
import { fmtNum } from "../../lib/format";
import { useAccount } from "../../stores/account";
import { useMarkets } from "../../stores/markets";
import { Button, ConfirmButton, Dialog, NumberInput, Row } from "../ui";
import { Labeled, Outcome } from "./OrderHelp";
import { TpLevelsEditor, TpLevelsList, rowsFromPosition, tpPayload } from "./TpLevels";

type Dlg = { kind: "limit" | "tpsl" | "margin" | "partial"; p: Position } | null;

const small = "h-6 px-2 text-label";

export function usePositionActions() {
  const [dlg, setDlg] = useState<Dlg>(null);
  const canTrade = useAccount((s) => Boolean(s.snap.active?.canTrade));
  const render = (p: Position) =>
    canTrade ? (
      <div className="flex justify-end gap-1">
        <Button className={small} variant="outline" title={t("Take Profit und Stop Loss setzen oder ändern")} onClick={() => setDlg({ kind: "tpsl", p })}>
          TP/SL
        </Button>
        <Button className={small} variant="outline" title={t("Einen Teil der Position zum Marktpreis schließen")} onClick={() => setDlg({ kind: "partial", p })}>
          {t("Teilweise")}
        </Button>
        <Button className={small} variant="outline" title={t("Position mit einer Limit-Order zu deinem Preis schließen")} onClick={() => setDlg({ kind: "limit", p })}>
          {t("Limit-Close")}
        </Button>
        {!p.isCross && (
          <Button className={small} variant="outline" title={t("Margin dieser isolierten Position hinzufügen oder entnehmen")} onClick={() => setDlg({ kind: "margin", p })}>
            Margin
          </Button>
        )}
        <ConfirmButton
          className={small}
          variant="outline"
          title={t("Position schließen und gleich groß in die Gegenrichtung eröffnen")}
          confirmLabel={t("Drehen?")}
          onConfirm={() => void act(t("Position drehen"), () => ipc.reversePosition(p.marketId))}
        >
          {t("Drehen")}
        </ConfirmButton>
        <ConfirmButton
          className={small}
          variant="outline"
          title={t("Ganze Position sofort zum Marktpreis schließen")}
          confirmLabel={t("Schließen?")}
          onConfirm={() => void act(t("Position schließen"), () => ipc.closePosition(p.marketId, "100"))}
        >
          {t("Schließen")}
        </ConfirmButton>
      </div>
    ) : null;
  const dialog = dlg && <PositionDialog dlg={dlg} onClose={() => setDlg(null)} />;
  const openTpsl = canTrade ? (p: Position) => setDlg({ kind: "tpsl", p }) : undefined;
  return { render, dialog, openTpsl };
}

function PositionDialog({ dlg, onClose }: { dlg: NonNullable<Dlg>; onClose: () => void }) {
  const p = dlg.p;
  const market = useMarkets((s) => s.byId[p.marketId]);
  const mark = useMarkets((s) => s.ctxs[p.marketId]?.markPx ?? p.markPx);
  const [px, setPx] = useState(mark ?? "");
  const [pct, setPct] = useState("50");
  const [usd, setUsd] = useState("");
  const name = market?.display ?? p.coin;
  const done = (r: unknown) => r !== null && onClose();

  if (dlg.kind === "limit")
    return (
      <Dialog title={t("Limit-Close · {name}", { name })} onClose={onClose}>
        <Row label="Position" value={`${fmtNum(p.szi)} ${market?.base ?? ""}`} />
        <NumberInput label={t("Preis")} value={px} onChange={setPx} />
        <NumberInput label={t("Anteil %")} value={pct} onChange={setPct} />
        <Button variant="primary" onClick={async () => done(await act(t("Limit-Close"), () => ipc.closePosition(p.marketId, pct || "100", px)))}>
          {t("Close-Order platzieren")}
        </Button>
      </Dialog>
    );
  if (dlg.kind === "partial")
    return (
      <Dialog title={t("Teil-Close · {name}", { name })} onClose={onClose}>
        <Row label="Position" value={`${fmtNum(p.szi)} ${market?.base ?? ""}`} />
        <div className="grid grid-cols-4 gap-1">
          {["25", "50", "75", "100"].map((v) => (
            <Button key={v} variant={pct === v ? "primary" : "outline"} onClick={() => setPct(v)}>
              {v}%
            </Button>
          ))}
        </div>
        <NumberInput label={t("Anteil %")} value={pct} onChange={setPct} />
        <Button variant="primary" onClick={async () => done(await act(t("Teil-Close"), () => ipc.closePosition(p.marketId, pct)))}>
          {t("Per Market schließen")}
        </Button>
      </Dialog>
    );
  if (dlg.kind === "tpsl") return <TpslDialog p={p} name={name} base={market?.base ?? ""} mark={mark} onClose={onClose} />;
  return (
    <Dialog title={t("Isolierte Margin · {name}", { name })} onClose={onClose}>
      <Row label={t("Aktuelle Margin")} value={fmtNum(p.marginUsed, 2)} />
      <Row label={t("Liq.-Preis")} value={fmtNum(p.liqPx)} />
      <NumberInput label="USD" value={usd} onChange={setUsd} />
      <div className="grid grid-cols-2 gap-2">
        <Button variant="outline" onClick={async () => done(await act("Margin", () => ipc.adjustMargin(p.marketId, usd)))}>
          {t("Hinzufügen")}
        </Button>
        <Button
          variant="outline"
          disabled={market?.marginRule === "strictIsolated"}
          title={market?.marginRule === "strictIsolated" ? t("Bei diesem Markt nicht entnehmbar") : undefined}
          onClick={async () => done(await act("Margin", () => ipc.adjustMargin(p.marketId, usd ? `-${usd}` : "0")))}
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
