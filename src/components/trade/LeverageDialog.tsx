import { useState } from "react";
import type { MarketEntry } from "../../bindings";
import { ipc } from "../../lib/ipc";
import { act } from "../../lib/actions";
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
    <Dialog title={`Hebel · ${market.display}`} onClose={onClose}>
      <Segmented
        value={isCross ? "cross" : "isolated"}
        onChange={(v) => setCross(v === "cross")}
        options={[
          { id: "cross", label: "Cross", disabled: market.marginRule !== "normal" },
          { id: "isolated", label: "Isolated" },
        ]}
      />
      {market.marginRule === "strictIsolated" && (
        <p className="text-label text-warning">Nur isoliert, Margin kann nicht entnommen werden.</p>
      )}
      {market.marginRule === "noCross" && <p className="text-label text-warning">Dieser Markt erlaubt nur isolierte Margin.</p>}
      <div className="flex items-baseline justify-between">
        <span className="text-label text-muted">Hebel</span>
        <span className="text-[22px] font-semibold tnum text-primary">{lev}x</span>
      </div>
      <Slider
        value={lev}
        onChange={(v) => setLev(Math.max(1, v))}
        min={1}
        max={max}
        marks={Array.from(new Set([1, Math.round(max / 4), Math.round(max / 2), Math.round((max * 3) / 4), max])).filter((x) => x >= 1)}
        format={(v) => `${v}x`}
        label="Hebel"
      />
      <p className="text-label text-muted">
        Markt-Maximum {market.maxLeverage ?? "–"}x, eigenes Risikolimit {riskCap}x.
        {tiers.length > 1 && " Bei großen Positionen sinkt der erlaubte Hebel:"}
      </p>
      {tiers.length > 1 && (
        <div className="flex flex-col gap-0.5 text-label text-secondary tnum">
          {tiers.map((t) => (
            <span key={t.lowerBound}>
              ab {Number(t.lowerBound).toLocaleString("de-DE")} USD: max. {t.maxLeverage}x
            </span>
          ))}
        </div>
      )}
      <Button
        variant="primary"
        onClick={async () => {
          const r = await act("Hebel", () => ipc.setLeverage(market.id, lev, isCross));
          if (r !== null) onClose();
        }}
      >
        Übernehmen
      </Button>
    </Dialog>
  );
}
