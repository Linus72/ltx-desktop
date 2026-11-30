import { useState } from "react";
import { X } from "lucide-react";
import type { OpenOrder, Position } from "../../bindings";
import { ipc } from "../../lib/ipc";
import { act } from "../../lib/actions";
import { fmtNum } from "../../lib/format";
import { useAccount } from "../../stores/account";
import { useMarkets } from "../../stores/markets";
import { Button, ConfirmButton, Dialog, NumberInput, Row } from "../ui";

type Dlg = { kind: "limit" | "tpsl" | "margin" | "partial"; p: Position } | null;

const small = "h-6 px-2 text-label";

export function usePositionActions() {
  const [dlg, setDlg] = useState<Dlg>(null);
  const canTrade = useAccount((s) => Boolean(s.snap.active?.canTrade));
  const render = (p: Position) =>
    canTrade ? (
      <div className="flex justify-end gap-1">
        <ConfirmButton
          className={small}
          variant="outline"
          confirmLabel="Schließen?"
          onConfirm={() => void act("Position schließen", () => ipc.closePosition(p.marketId, "100"))}
        >
          Market
        </ConfirmButton>
        <Button className={small} variant="outline" onClick={() => setDlg({ kind: "limit", p })}>
          Limit
        </Button>
        <Button className={small} variant="outline" onClick={() => setDlg({ kind: "partial", p })}>
          Teil
        </Button>
        <Button className={small} variant="outline" onClick={() => setDlg({ kind: "tpsl", p })}>
          TP/SL
        </Button>
        <ConfirmButton
          className={small}
          variant="outline"
          confirmLabel="Drehen?"
          onConfirm={() => void act("Position drehen", () => ipc.reversePosition(p.marketId))}
        >
          Reverse
        </ConfirmButton>
        {!p.isCross && (
          <Button className={small} variant="outline" onClick={() => setDlg({ kind: "margin", p })}>
            Margin
          </Button>
        )}
      </div>
    ) : null;
  const dialog = dlg && <PositionDialog dlg={dlg} onClose={() => setDlg(null)} />;
  return { render, dialog };
}

function PositionDialog({ dlg, onClose }: { dlg: NonNullable<Dlg>; onClose: () => void }) {
  const p = dlg.p;
  const market = useMarkets((s) => s.byId[p.marketId]);
  const mark = useMarkets((s) => s.ctxs[p.marketId]?.markPx ?? p.markPx);
  const [px, setPx] = useState(mark ?? "");
  const [pct, setPct] = useState("50");
  const [tp, setTp] = useState(p.tp ?? "");
  const [sl, setSl] = useState(p.sl ?? "");
  const [usd, setUsd] = useState("");
  const name = market?.display ?? p.coin;
  const done = (r: unknown) => r !== null && onClose();

  if (dlg.kind === "limit")
    return (
      <Dialog title={`Limit-Close · ${name}`} onClose={onClose}>
        <Row label="Position" value={`${fmtNum(p.szi)} ${market?.base ?? ""}`} />
        <NumberInput label="Preis" value={px} onChange={setPx} />
        <NumberInput label="Anteil %" value={pct} onChange={setPct} />
        <Button variant="primary" onClick={async () => done(await act("Limit-Close", () => ipc.closePosition(p.marketId, pct || "100", px)))}>
          Close-Order platzieren
        </Button>
      </Dialog>
    );
  if (dlg.kind === "partial")
    return (
      <Dialog title={`Teil-Close · ${name}`} onClose={onClose}>
        <Row label="Position" value={`${fmtNum(p.szi)} ${market?.base ?? ""}`} />
        <div className="grid grid-cols-4 gap-1">
          {["25", "50", "75", "100"].map((v) => (
            <Button key={v} variant={pct === v ? "primary" : "outline"} onClick={() => setPct(v)}>
              {v}%
            </Button>
          ))}
        </div>
        <NumberInput label="Anteil %" value={pct} onChange={setPct} />
        <Button variant="primary" onClick={async () => done(await act("Teil-Close", () => ipc.closePosition(p.marketId, pct)))}>
          Per Market schließen
        </Button>
      </Dialog>
    );
  if (dlg.kind === "tpsl")
    return (
      <Dialog title={`TP/SL · ${name}`} onClose={onClose}>
        <Row label="Einstieg" value={fmtNum(p.entryPx)} />
        <Row label="Mark" value={fmtNum(mark)} />
        <NumberInput label="Take Profit" value={tp} onChange={setTp} />
        <NumberInput label="Stop Loss" value={sl} onChange={setSl} />
        <p className="text-label text-muted">Gilt für die gesamte Position. Leere Felder entfernen TP bzw. SL.</p>
        <Button
          variant="primary"
          onClick={async () => done(await act("TP/SL", () => ipc.setPositionTpsl(p.marketId, tp || null, sl || null)))}
        >
          Speichern
        </Button>
      </Dialog>
    );
  return (
    <Dialog title={`Isolierte Margin · ${name}`} onClose={onClose}>
      <Row label="Aktuelle Margin" value={fmtNum(p.marginUsed, 2)} />
      <Row label="Liq.-Preis" value={fmtNum(p.liqPx)} />
      <NumberInput label="USD" value={usd} onChange={setUsd} />
      <div className="grid grid-cols-2 gap-2">
        <Button variant="outline" onClick={async () => done(await act("Margin", () => ipc.adjustMargin(p.marketId, usd)))}>
          Hinzufügen
        </Button>
        <Button
          variant="outline"
          disabled={market?.marginRule === "strictIsolated"}
          title={market?.marginRule === "strictIsolated" ? "Bei diesem Markt nicht entnehmbar" : undefined}
          onClick={async () => done(await act("Margin", () => ipc.adjustMargin(p.marketId, usd ? `-${usd}` : "0")))}
        >
          Entnehmen
        </Button>
      </div>
    </Dialog>
  );
}

export function orderActions(o: OpenOrder) {
  return (
    <button
      aria-label="Order stornieren"
      title="Stornieren"
      onClick={() => void act("Storno", () => ipc.cancelOrders([o.oid]))}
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
        <ConfirmButton className={small} variant="outline" onConfirm={() => void act("Storno", () => ipc.cancelAll(marketId))}>
          Markt stornieren
        </ConfirmButton>
      )}
      <ConfirmButton className={small} variant="outline" confirmLabel="Alle stornieren?" onConfirm={() => void act("Storno", () => ipc.cancelAll(null))}>
        Alle stornieren
      </ConfirmButton>
    </div>
  );
}
