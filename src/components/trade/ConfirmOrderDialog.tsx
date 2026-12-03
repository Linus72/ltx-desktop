import type { MarketEntry, OrderDraft, OrderPreview } from "../../bindings";
import { fmtNum } from "../../lib/format";
import { t } from "../../lib/i18n";
import { Button, Dialog, Row } from "../ui";
import { TpLevelsList } from "./TpLevels";
import { signedUsd } from "./OrderHelp";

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
    <Dialog title={t("Order bestätigen")} onClose={onClose}>
      <div className="flex items-center justify-between">
        <span className="text-nav font-semibold">{market.display}</span>
        <span className={buy ? "text-long" : "text-short"}>
          {KIND[draft.kind]} {buy ? t("Kauf") : t("Verkauf")}
          {draft.reduceOnly ? " · Reduce-only" : ""}
        </span>
      </div>
      <div className="flex flex-col gap-1 rounded-control bg-panel p-2">
        {preview.triggerPx && <Row label="Trigger" value={fmtNum(preview.triggerPx)} />}
        {preview.px && <Row label={draft.kind === "market" ? t("Preisgrenze") : t("Preis")} value={fmtNum(preview.px)} />}
        <Row label={t("Größe")} value={`${fmtNum(preview.sz)} ${market.base}`} />
        <Row label={t("Wert")} value={fmtNum(preview.notional, 2)} />
        {preview.estPx && <Row label={t("Ø Preis (geschätzt)")} value={fmtNum(preview.estPx)} />}
        {preview.margin && <Row label="Margin" value={fmtNum(preview.margin, 2)} />}
        {preview.liqPx && <Row label={t("Liq.-Preis (geschätzt)")} value={fmtNum(preview.liqPx)} />}
        {preview.fee && <Row label={t("Gebühr (max.)")} value={fmtNum(preview.fee, 4)} />}
        {preview.tp && <Row label="Take Profit" value={fmtNum(preview.tp)} />}
        {preview.sl && <Row label="Stop Loss" value={fmtNum(preview.sl)} />}
        {preview.tpLevels.length > 0 && <TpLevelsList levels={preview.tpLevels} />}
        {preview.tpPnl && (
          <Row
            label={preview.tpLevels.length > 0 ? t("Gewinn, wenn alle TPs greifen") : t("Gewinn bei TP")}
            value={<span className="text-long">{signedUsd(preview.tpPnl)}</span>}
          />
        )}
        {preview.slPnl && <Row label={t("Verlust bei SL")} value={<span className="text-short">{signedUsd(preview.slPnl)}</span>} />}
        {preview.rewardRisk && <Row label={t("Chance zu Risiko")} value={`1 : ${fmtNum(preview.rewardRisk, 2)}`} />}
        {preview.legs.length > 0 && <Row label={t("Einzelorders")} value={preview.legs.length} />}
      </div>
      {preview.warnings.map((w) => (
        <p key={w} className="text-label text-warning">
          {w}
        </p>
      ))}
      <div className="grid grid-cols-2 gap-2">
        <Button variant="outline" onClick={onClose}>
          {t("Abbrechen")}
        </Button>
        <Button variant={buy ? "long" : "short"} autoFocus onClick={onConfirm}>
          {t("Senden")}
        </Button>
      </div>
    </Dialog>
  );
}
