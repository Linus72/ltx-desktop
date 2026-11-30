import { useNav } from "../../stores/nav";
import { useAccount } from "../../stores/account";
import { fmtNum, fmtPct, signClass } from "../../lib/format";
import { t } from "../../lib/i18n";
import { Button, Row } from "../ui";

export function AccountOverview({ kind }: { kind: "perp" | "spot" }) {
  const go = useNav((s) => s.go);
  const snap = useAccount((s) => s.snap);
  const sm = snap.summary;
  if (!snap.active) {
    return (
      <div className="flex flex-col gap-3 p-3">
        <span className="text-data text-primary">{kind === "perp" ? t("Konto") : t("Guthaben")}</span>
        <p className="text-data text-muted">{t("Kein Konto verbunden.")}</p>
        <Button variant="outline" onClick={() => go("settings")}>
          {t("Wallet verbinden")}
        </Button>
      </div>
    );
  }
  const ratio = Number(sm.marginRatioPct ?? 0);
  return (
    <div className="flex flex-col gap-2 p-3">
      <div className="flex items-center justify-between">
        <span className="text-data text-primary">{kind === "perp" ? t("Konto") : t("Guthaben")}</span>
        {!snap.active.canTrade && <span className="text-label text-warning">{t("Nur lesen||account")}</span>}
      </div>
      {snap.loading && <span className="text-label text-muted">{t("Lade Kontodaten…")}</span>}
      {kind === "perp" ? (
        <>
          <Row label={t("Kontowert")} value={`$${fmtNum(sm.perpValue, 2)}`} />
          <Row
            label={t("Unrealisierter PnL")}
            value={<span className={signClass(sm.unrealizedPnl)}>{fmtNum(sm.unrealizedPnl, 2)}</span>}
          />
          <Row label={t("Genutzte Margin")} value={`$${fmtNum(sm.marginUsed, 2)}`} />
          <Row label={t("Margin-Auslastung")} value={sm.marginUsagePct != null ? fmtPct(sm.marginUsagePct, 2, false) : "–"} />
          <Row
            label={t("Margin-Ratio")}
            value={
              <span className={ratio > 70 ? "text-short" : ratio > 40 ? "text-warning" : ""}>
                {sm.marginRatioPct != null ? fmtPct(sm.marginRatioPct, 2, false) : "–"}
              </span>
            }
          />
          <Row label={t("Auszahlbar")} value={`$${fmtNum(sm.withdrawable, 2)}`} />
          <Row label={t("Spot-Guthaben")} value={`$${fmtNum(sm.spotValue, 2)}`} />
        </>
      ) : (
        <>
          <Row label={t("Spot gesamt")} value={`$${fmtNum(sm.spotValue, 2)}`} />
          {snap.balances.slice(0, 8).map((b) => (
            <Row key={b.coin} label={b.coin} value={fmtNum(b.available)} />
          ))}
        </>
      )}
    </div>
  );
}
