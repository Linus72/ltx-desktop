import { useCallback, useEffect, useState } from "react";
import { ChevronDown, ChevronRight, Scale } from "lucide-react";
import type { SizeCalc } from "../../bindings";
import { ipc } from "../../lib/ipc";
import { fmtNum } from "../../lib/format";
import { useMarkets } from "../../stores/markets";
import { useOrderForm } from "../../stores/orderForm";
import { useRisk } from "../../stores/risk";
import { Button, NumberInput, Row } from "../ui";
import { t } from "../../lib/i18n";

export function RiskSizeBlock({ marketId }: { marketId: string }) {
  const rules = useRisk((s) => s.status?.rules);
  const setups = useRisk((s) => s.setups);
  const market = useMarkets((s) => s.byId[marketId]);
  const mark = useMarkets((s) => s.ctxs[marketId]?.markPx ?? null);
  const f = useOrderForm();
  const [open, setOpen] = useState(Boolean(rules?.fixedRisk));
  const [risk, setRisk] = useState("");
  const [entry, setEntry] = useState("");
  const [stop, setStop] = useState("");
  const [target, setTarget] = useState("");
  const [calc, setCalc] = useState<SizeCalc | null>(null);

  useEffect(() => {
    if (rules?.fixedRisk) setOpen(true);
  }, [rules?.fixedRisk]);

  const entryUsed = entry || (f.kind === "limit" ? f.px : "") || "";
  const refPx = Number(entryUsed || mark || 0);
  const isBuy = stop !== "" && Number(stop) < refPx;

  useEffect(() => {
    if (!open || !marketId || stop.trim() === "") {
      setCalc(null);
      return;
    }
    const t = setTimeout(() => {
      ipc
        .riskSize({ marketId, isBuy, entry: entryUsed || null, stop, target: target || null, risk: risk || null })
        .then(setCalc)
        .catch(() => setCalc(null));
    }, 120);
    return () => clearTimeout(t);
  }, [open, marketId, isBuy, entryUsed, stop, target, risk]);

  const apply = useCallback(() => {
    if (!calc?.size) return;
    const form = useOrderForm.getState();
    form.set({
      size: calc.size,
      sizeUnit: "base",
      sizePct: 0,
      tpsl: true,
      sl: stop,
      tps: [{ px: target, pct: "100" }],
      ...(form.kind === "limit" && entry ? { px: entry } : {}),
    });
  }, [calc, stop, target, entry]);

  const fixedRisk = Boolean(rules?.fixedRisk);
  useEffect(() => {
    if (fixedRisk && calc?.size && calc.errors.length === 0) apply();
  }, [fixedRisk, calc, apply]);

  return (
    <div className="flex flex-col gap-2 rounded-control border border-hairline p-2">
      <button className="flex items-center gap-1.5 text-left text-data font-medium text-primary" onClick={() => setOpen((v) => !v)}>
        {open ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
        <Scale size={13} strokeWidth={1.75} className="text-accent" />
        <span className="flex-1">{t("Größe nach Risiko")}</span>
        {rules && <span className="rounded-full bg-elevated px-2 text-label tnum text-secondary">1 R = {fmtNum(rules.riskUsd)} USD</span>}
      </button>
      {open && (
        <>
          <div className="grid grid-cols-2 gap-2">
            <NumberInput label={t("Risiko")} value={risk} placeholder={rules?.riskUsd} onChange={setRisk} suffix="USD" />
            <NumberInput label={t("Einstieg")} value={entry} placeholder={f.kind === "limit" && f.px ? f.px : (mark ?? "")} onChange={setEntry} />
            <NumberInput label="Stop" value={stop} onChange={setStop} />
            <NumberInput label={t("Ziel")} value={target} onChange={setTarget} />
          </div>
          <div className="flex flex-col gap-1 rounded-control bg-elevated p-2">
            <Row label={t("Größe")} value={calc?.size ? `${fmtNum(calc.size)} ${market?.base ?? ""}` : "–"} />
            <Row label={t("Positionswert")} value={calc?.notional ? `${fmtNum(calc.notional, 2)} USD` : "–"} />
            <Row label={t("Chance zu Risiko")} value={calc?.rr ? `1 : ${fmtNum(calc.rr, 2)}` : "–"} />
            <Row label={t("Abstand zum Stop")} value={calc?.distancePct ? `${calc.distancePct} %` : "–"} />
            <Row label={t("Margin (aktueller Hebel)")} value={calc?.margin ? `${fmtNum(calc.margin, 2)} USD` : "–"} />
          </div>
          {calc?.errors.map((e) => (
            <span key={e} className="text-label text-warning">
              {e}
            </span>
          ))}
          <div className="flex items-center gap-2">
            <select
              value={f.setup}
              onChange={(e) => f.set({ setup: e.target.value })}
              aria-label={t("Setup-Tag")}
              className="h-input min-w-0 flex-1 rounded-control border border-hairline bg-elevated px-2 text-data text-primary outline-none focus:border-accent"
            >
              <option value="">{t("Ohne Setup-Tag")}</option>
              {setups.map((s) => (
                <option key={s} value={s}>
                  {s}
                </option>
              ))}
            </select>
            <Button variant="outline" disabled={!calc?.size || (calc?.errors.length ?? 0) > 0} onClick={apply}>
              {t("Übernehmen")}
            </Button>
          </div>
        </>
      )}
    </div>
  );
}
