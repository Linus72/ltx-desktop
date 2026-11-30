import type { MarketEntry, OrderDraft, OrderPreview } from "../../bindings";
import { fmtNum } from "../../lib/format";
import { Button, Dialog, Row } from "../ui";

const KIND: Record<string, string> = {
  market: "Market",
  limit: "Limit",
  stopMarket: "Stop Market",
  stopLimit: "Stop Limit",
  takeMarket: "Take Profit Market",
  takeLimit: "Take Profit Limit",
  scale: "Scale",
  twap: "TWAP",
};

export function ConfirmOrderDialog({
  market,
  draft,
  preview,
  onConfirm,
  onClose,
}: {
  market: MarketEntry;
  draft: OrderDraft;
  preview: OrderPreview;
  onConfirm: () => void;
  onClose: () => void;
}) {
  const buy = draft.side === "buy";
  return (
    <Dialog title="Order bestätigen" onClose={onClose}>
      <div className="flex items-center justify-between">
        <span className="text-nav font-semibold">{market.display}</span>
        <span className={buy ? "text-long" : "text-short"}>
          {KIND[draft.kind]} {buy ? "Kauf" : "Verkauf"}
          {draft.reduceOnly ? " · Reduce-only" : ""}
        </span>
      </div>
      <div className="flex flex-col gap-1 rounded-control bg-panel p-2">
        {preview.triggerPx && <Row label="Trigger" value={fmtNum(preview.triggerPx)} />}
        {preview.px && <Row label={draft.kind === "market" ? "Preisgrenze" : "Preis"} value={fmtNum(preview.px)} />}
        <Row label="Größe" value={`${fmtNum(preview.sz)} ${market.base}`} />
        <Row label="Wert" value={fmtNum(preview.notional, 2)} />
        {preview.estPx && <Row label="Ø Preis (geschätzt)" value={fmtNum(preview.estPx)} />}
        {preview.margin && <Row label="Margin" value={fmtNum(preview.margin, 2)} />}
        {preview.liqPx && <Row label="Liq.-Preis (geschätzt)" value={fmtNum(preview.liqPx)} />}
        {preview.fee && <Row label="Gebühr (max.)" value={fmtNum(preview.fee, 4)} />}
        {preview.tp && <Row label="Take Profit" value={fmtNum(preview.tp)} />}
        {preview.sl && <Row label="Stop Loss" value={fmtNum(preview.sl)} />}
        {preview.legs.length > 0 && <Row label="Einzelorders" value={preview.legs.length} />}
      </div>
      {preview.warnings.map((w) => (
        <p key={w} className="text-label text-warning">
          {w}
        </p>
      ))}
      <div className="grid grid-cols-2 gap-2">
        <Button variant="outline" onClick={onClose}>
          Abbrechen
        </Button>
        <Button variant={buy ? "long" : "short"} autoFocus onClick={onConfirm}>
          Senden
        </Button>
      </div>
    </Dialog>
  );
}
