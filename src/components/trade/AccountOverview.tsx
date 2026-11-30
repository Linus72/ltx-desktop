import { useNav } from "../../stores/nav";
import { useAccount } from "../../stores/account";
import { fmtNum, fmtPct, signClass } from "../../lib/format";
import { Button, Row } from "../ui";

export function AccountOverview({ kind }: { kind: "perp" | "spot" }) {
  const go = useNav((s) => s.go);
  const snap = useAccount((s) => s.snap);
  const sm = snap.summary;
  if (!snap.active) {
    return (
      <div className="flex flex-col gap-3 p-3">
        <span className="text-data text-primary">{kind === "perp" ? "Konto" : "Guthaben"}</span>
        <p className="text-data text-muted">Kein Konto verbunden.</p>
        <Button variant="outline" onClick={() => go("settings")}>
          Wallet verbinden
        </Button>
      </div>
    );
  }
  const ratio = Number(sm.marginRatioPct ?? 0);
  return (
    <div className="flex flex-col gap-2 p-3">
      <div className="flex items-center justify-between">
        <span className="text-data text-primary">{kind === "perp" ? "Konto" : "Guthaben"}</span>
        {!snap.active.canTrade && <span className="text-label text-warning">Nur lesen</span>}
      </div>
      {snap.loading && <span className="text-label text-muted">Lade Kontodaten…</span>}
      {kind === "perp" ? (
        <>
          <Row label="Kontowert" value={`$${fmtNum(sm.perpValue, 2)}`} />
          <Row
            label="Unrealisierter PnL"
            value={<span className={signClass(sm.unrealizedPnl)}>{fmtNum(sm.unrealizedPnl, 2)}</span>}
          />
          <Row label="Genutzte Margin" value={`$${fmtNum(sm.marginUsed, 2)}`} />
          <Row label="Margin-Auslastung" value={sm.marginUsagePct != null ? fmtPct(sm.marginUsagePct, 2, false) : "–"} />
          <Row
            label="Margin-Ratio"
            value={
              <span className={ratio > 70 ? "text-short" : ratio > 40 ? "text-warning" : ""}>
                {sm.marginRatioPct != null ? fmtPct(sm.marginRatioPct, 2, false) : "–"}
              </span>
            }
          />
          <Row label="Auszahlbar" value={`$${fmtNum(sm.withdrawable, 2)}`} />
          <Row label="Spot-Guthaben" value={`$${fmtNum(sm.spotValue, 2)}`} />
        </>
      ) : (
        <>
          <Row label="Spot gesamt" value={`$${fmtNum(sm.spotValue, 2)}`} />
          {snap.balances.slice(0, 8).map((b) => (
            <Row key={b.coin} label={b.coin} value={fmtNum(b.available)} />
          ))}
        </>
      )}
    </div>
  );
}
