import { useState } from "react";
import type { MarketEntry } from "../../bindings";
import { ipc } from "../../lib/ipc";
import { act } from "../../lib/actions";
import { locale, t } from "../../lib/i18n";
import { useSettings } from "../../stores/settings";
import { Button, Dialog, Segmented } from "../ui";
import { Slider } from "../Slider";

export function LeverageDialog({
  market,
  current,
  cross,
  onClose,
}: {
  market: MarketEntry;
  current: number;
  cross: boolean;
  onClose: () => void;
}) {
  const riskCap = useSettings((s) => s.s?.risk.maxLeverage ?? 10);
  const max = Math.max(1, Math.min(market.maxLeverage ?? 1, riskCap));
  const [lev, setLev] = useState(Math.min(current, max));
  const [isCross, setCross] = useState(cross && market.marginRule === "normal");
  const tiers = market.marginTiers;
  return (
    <Dialog title={t("Hebel · {market}", { market: market.display })} onClose={onClose}>
      <Segmented
        value={isCross ? "cross" : "isolated"}
        onChange={(v) => setCross(v === "cross")}
        options={[
          { id: "cross", label: "Cross", disabled: market.marginRule !== "normal" },
          { id: "isolated", label: "Isolated" },
        ]}
      />
      <p className="text-label leading-4 text-muted">
        {isCross
          ? t("Cross: Alle Cross-Positionen teilen sich dein freies Guthaben als Sicherheit. Das fängt Schwankungen besser ab, im schlimmsten Fall steht aber das ganze Guthaben auf dem Spiel.")
          : t("Isolated: Diese Position bekommt ihre eigene, feste Margin. Wird sie liquidiert, verlierst du höchstens diese Margin, der Rest deines Guthabens bleibt unberührt.")}
      </p>
      {market.marginRule === "strictIsolated" && (
        <p className="text-label text-warning">{t("Nur isoliert, Margin kann nicht entnommen werden.")}</p>
      )}
      {market.marginRule === "noCross" && <p className="text-label text-warning">{t("Dieser Markt erlaubt nur isolierte Margin.")}</p>}
      <div className="flex items-baseline justify-between">
        <span className="text-label text-muted">{t("Hebel")}</span>
        <span className="text-[22px] font-semibold tnum text-primary">{lev}x</span>
      </div>
      <Slider
        value={lev}
        onChange={(v) => setLev(Math.max(1, v))}
        min={1}
        max={max}
        marks={Array.from(new Set([1, Math.round(max / 4), Math.round(max / 2), Math.round((max * 3) / 4), max])).filter((x) => x >= 1)}
        format={(v) => `${v}x`}
        label={t("Hebel")}
      />
      <p className="text-label leading-4 text-muted">
        {t("Bei {lev}x bewegen 100 USD Margin eine Position von {value} USD. Gewinne und Verluste wachsen mit, und der Liquidationspreis rückt näher an den Einstieg.", {
          lev,
          value: (100 * lev).toLocaleString(locale()),
        })}
      </p>
      <p className="text-label text-muted">
        {t("Markt-Maximum {max}x, eigenes Risikolimit {cap}x.", { max: market.maxLeverage ?? "–", cap: riskCap })}
        {tiers.length > 1 && ` ${t("Bei großen Positionen sinkt der erlaubte Hebel:")}`}
      </p>
      {tiers.length > 1 && (
        <div className="flex flex-col gap-0.5 text-label text-secondary tnum">
          {tiers.map((tier) => (
            <span key={tier.lowerBound}>
              {t("ab {amount} USD: max. {lev}x", { amount: Number(tier.lowerBound).toLocaleString(locale()), lev: tier.maxLeverage })}
            </span>
          ))}
        </div>
      )}
      <Button
        variant="primary"
        onClick={async () => {
          const r = await act(t("Hebel"), () => ipc.setLeverage(market.id, lev, isCross));
          if (r !== null) onClose();
        }}
      >
        {t("Übernehmen")}
      </Button>
    </Dialog>
  );
}
