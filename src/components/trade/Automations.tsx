import { useEffect, useState } from "react";
import { Plus, Trash2 } from "lucide-react";
import type { AutoTemplate, Automation, PositionPlan, TrailKind } from "../../bindings";
import { ipc } from "../../lib/ipc";
import { act } from "../../lib/actions";
import { locale, t } from "../../lib/i18n";
import { fmtNum } from "../../lib/format";
import { useOrderForm } from "../../stores/orderForm";
import { Button, Checkbox, Dialog, NumberInput, Row, Segmented } from "../ui";
import { useLicensed } from "../../stores/license";
import { ProLocked } from "../license/ProGate";

export const DEFAULT_AUTO: Automation = {
  breakeven: true,
  beAtR: "1",
  beBufferBps: "10",
  beDone: false,
  partials: [
    { atR: "1", pct: "50", done: false },
    { atR: "2", pct: "25", done: false },
  ],
  trail: "off",
  trailPct: "1",
  atrMult: "2",
  interval: "15m",
  swingLookback: 5,
  trailOid: null,
  trailBest: null,
  timeStopMin: null,
  timeStopR: "0.5",
  bestR: "0",
  timeDone: false,
};

const INTERVALS = ["1m", "5m", "15m", "1h", "4h"] as const;

export function AutomationEditor({ value, onChange }: { value: Automation; onChange: (a: Automation) => void }) {
  const a = value;
  const set = (p: Partial<Automation>) => onChange({ ...a, ...p });
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center gap-2">
        <Checkbox checked={a.breakeven} onChange={(v) => set({ breakeven: v })} label={t("Einstand")} />
        {a.breakeven && (
          <>
            <NumberInput className="w-24" label={t("bei")} value={a.beAtR} onChange={(v) => set({ beAtR: v })} suffix="R" />
            <NumberInput className="w-28" label={t("Puffer")} value={a.beBufferBps} onChange={(v) => set({ beBufferBps: v })} suffix="bps" />
          </>
        )}
      </div>
      <div className="flex flex-col gap-1">
        <div className="flex items-center justify-between text-label text-muted">
          <span>{t("Teilverkäufe")}</span>
          {a.partials.length < 3 && (
            <button className="flex items-center gap-1 hover:text-primary" onClick={() => set({ partials: [...a.partials, { atR: "3", pct: "25", done: false }] })}>
              <Plus size={11} /> {t("hinzufügen")}
            </button>
          )}
        </div>
        {a.partials.map((p, i) => (
          <div key={i} className="flex items-center gap-2">
            <NumberInput
              className="flex-1"
              label={t("bei")}
              value={p.atR}
              onChange={(v) => set({ partials: a.partials.map((x, j) => (j === i ? { ...x, atR: v } : x)) })}
              suffix="R"
            />
            <NumberInput
              className="flex-1"
              label={t("Anteil")}
              value={p.pct}
              onChange={(v) => set({ partials: a.partials.map((x, j) => (j === i ? { ...x, pct: v } : x)) })}
              suffix="%"
            />
            <button className="text-muted hover:text-short" title={t("Entfernen")} onClick={() => set({ partials: a.partials.filter((_, j) => j !== i) })}>
              <Trash2 size={12} />
            </button>
          </div>
        ))}
      </div>
      <div className="flex flex-col gap-1">
        <span className="text-label text-muted">Trailing</span>
        <Segmented<TrailKind>
          value={a.trail}
          onChange={(v) => set({ trail: v })}
          options={[
            { id: "off", label: t("Aus") },
            { id: "pct", label: "%" },
            { id: "atr", label: "ATR" },
            { id: "swing", label: "Swing" },
          ]}
        />
        {a.trail === "pct" && <NumberInput label={t("Abstand")} value={a.trailPct} onChange={(v) => set({ trailPct: v })} suffix="%" />}
        {(a.trail === "atr" || a.trail === "swing") && (
          <div className="flex items-center gap-2">
            {a.trail === "atr" ? (
              <NumberInput className="flex-1" label="ATR 14 ×" value={a.atrMult} onChange={(v) => set({ atrMult: v })} />
            ) : (
              <NumberInput
                className="flex-1"
                label="Lookback"
                value={String(a.swingLookback)}
                onChange={(v) => set({ swingLookback: Math.max(1, Math.round(Number(v) || 1)) })}
                suffix={t("Kerzen||bars")}
              />
            )}
            <Segmented value={a.interval} onChange={(v) => set({ interval: v })} options={INTERVALS.map((i) => ({ id: i, label: i }))} />
          </div>
        )}
      </div>
      <div className="flex items-center gap-2">
        <Checkbox checked={a.timeStopMin != null} onChange={(v) => set({ timeStopMin: v ? 60 : null })} label={t("Zeit-Stop")} />
        {a.timeStopMin != null && (
          <>
            <NumberInput
              className="w-28"
              label={t("nach")}
              value={String(a.timeStopMin)}
              onChange={(v) => set({ timeStopMin: Math.max(1, Math.round(Number(v) || 1)) })}
              suffix="min"
            />
            <NumberInput className="w-24" label={t("ohne +")} value={a.timeStopR} onChange={(v) => set({ timeStopR: v })} suffix="R" />
          </>
        )}
      </div>
    </div>
  );
}

export function AutomationsSection() {
  const f = useOrderForm();
  const [templates, setTemplates] = useState<AutoTemplate[]>([]);
  const [name, setName] = useState("");
  useEffect(() => {
    void ipc.proTemplates().then(setTemplates).catch(() => setTemplates([]));
  }, []);
  const on = f.auto != null;
  return (
    <div className="flex flex-col gap-2 rounded-control bg-elevated p-2">
      <div className="flex items-center justify-between">
        <Checkbox checked={on} onChange={(v) => f.set({ auto: v ? (templates[0]?.auto ?? DEFAULT_AUTO) : null })} label={t("Automationen")} />
        {on && templates.length > 0 && (
          <select
            className="h-6 rounded-control border border-hairline bg-panel px-1 text-label"
            value=""
            onChange={(e) => {
              const t = templates.find((x) => String(x.id) === e.target.value);
              if (t) f.set({ auto: t.auto });
            }}
          >
            <option value="">{t("Vorlage…")}</option>
            {templates.map((t) => (
              <option key={t.id} value={t.id}>
                {t.name}
              </option>
            ))}
          </select>
        )}
      </div>
      {on && f.auto && (
        <>
          <AutomationEditor value={f.auto} onChange={(a) => f.set({ auto: a })} />
          <div className="flex items-center gap-2">
            <input
              className="h-6 flex-1 rounded-control border border-hairline bg-panel px-2 text-label"
              placeholder={t("Name der Vorlage")}
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
            <Button
              variant="outline"
              disabled={!name.trim()}
              onClick={async () => {
                const auto = useOrderForm.getState().auto;
                if (!auto) return;
                const r = await act(t("Vorlage||template"), () => ipc.proTemplateSave(name.trim(), auto));
                if (r) {
                  setTemplates(r);
                  setName("");
                }
              }}
            >
              {t("Speichern")}
            </Button>
          </div>
        </>
      )}
      <TargetsEditor />
    </div>
  );
}

function TargetsEditor() {
  const targets = useOrderForm((s) => s.targets);
  const set = useOrderForm((s) => s.set);
  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-center justify-between text-label text-muted">
        <span>{t("Ziele (Bracket)")}</span>
        {targets.length < 3 && (
          <button className="flex items-center gap-1 hover:text-primary" onClick={() => set({ targets: [...targets, { px: "", pct: targets.length ? "25" : "50" }] })}>
            <Plus size={11} /> {t("Ziel")}
          </button>
        )}
      </div>
      {targets.map((tg, i) => (
        <div key={i} className="flex items-center gap-2">
          <NumberInput
            className="flex-1"
            label={t("Z{n}", { n: i + 1 })}
            value={tg.px}
            onChange={(v) => set({ targets: targets.map((x, j) => (j === i ? { ...x, px: v } : x)) })}
          />
          <NumberInput
            className="w-24"
            value={tg.pct}
            onChange={(v) => set({ targets: targets.map((x, j) => (j === i ? { ...x, pct: v } : x)) })}
            suffix="%"
          />
          <button className="text-muted hover:text-short" title={t("Entfernen")} onClick={() => set({ targets: targets.filter((_, j) => j !== i) })}>
            <Trash2 size={12} />
          </button>
        </div>
      ))}
    </div>
  );
}

function rulesText(p: PositionPlan): string[] {
  const out: string[] = [];
  const a = p.auto;
  if (a?.breakeven) out.push(`${t("Einstand bei {r} R", { r: a.beAtR })}${a.beDone ? " ✓" : ""}`);
  a?.partials.forEach((x) => out.push(`${t("{pct} % bei {r} R", { pct: x.pct, r: x.atR })}${x.done ? " ✓" : ""}`));
  if (a && a.trail !== "off") out.push(`Trailing ${a.trail === "pct" ? `${a.trailPct} %` : a.trail === "atr" ? `ATR × ${a.atrMult} (${a.interval})` : `Swing ${a.swingLookback} × ${a.interval}`}`);
  if (a?.timeStopMin != null) out.push(t("Zeit-Stop {min} min ohne +{r} R", { min: a.timeStopMin, r: a.timeStopR }));
  p.targets.forEach((x, i) => out.push(`${t("Ziel {n}: {pct} % @ {px}", { n: i + 1, pct: x.pct, px: x.px })}${x.done ? " ✓" : ""}`));
  return out;
}

export function PlanDialog({ plan, onClose }: { plan: PositionPlan; onClose: () => void }) {
  const [edit, setEdit] = useState<Automation | null>(null);
  const pro = useLicensed();
  const rules = rulesText(plan);
  return (
    <Dialog title={`Plan · ${plan.coin}`} onClose={onClose}>
      <Row label={t("Modus")} value={plan.mode === "stealth" ? t("Stealth-Stop (lokal)") : t("Stop an der Börse")} />
      <Row label="Stop" value={fmtNum(plan.stop)} />
      {plan.emergency && <Row label={t("Notfall-Stop")} value={fmtNum(plan.emergency)} />}
      {plan.takeProfit && <Row label={t("Ziel")} value={fmtNum(plan.takeProfit)} />}
      <Row label={t("Bestes R")} value={plan.auto ? plan.auto.bestR : "–"} />
      <div className="flex flex-col gap-0.5 text-label">
        {rules.length ? rules.map((r) => <span key={r}>{r}</span>) : <span className="text-muted">{t("Keine Automationen")}</span>}
      </div>
      {!pro ? (
        <ProLocked what={t("Automationen")} compact />
      ) : edit ? (
        <>
          <AutomationEditor value={edit} onChange={setEdit} />
          <div className="grid grid-cols-2 gap-2">
            <Button variant="outline" onClick={() => setEdit(null)}>
              {t("Abbrechen")}
            </Button>
            <Button
              variant="primary"
              onClick={async () => {
                const r = await act(t("Automationen"), () => ipc.proSetAuto(plan.id, edit));
                if (r !== null) setEdit(null);
              }}
            >
              {t("Übernehmen")}
            </Button>
          </div>
        </>
      ) : (
        <div className="grid grid-cols-2 gap-2">
          <Button variant="outline" onClick={() => setEdit(plan.auto ?? DEFAULT_AUTO)}>
            {t("Regeln ändern")}
          </Button>
          {plan.auto ? (
            <Button variant="outline" onClick={() => void act(t("Automationen"), () => ipc.proSetAuto(plan.id, null))}>
              {t("Automationen aus")}
            </Button>
          ) : (
            <span />
          )}
        </div>
      )}
      <div className="flex max-h-48 flex-col gap-0.5 overflow-auto rounded-control bg-elevated p-2 text-label">
        {[...plan.log].reverse().map((e, i) => (
          <div key={i} className="flex gap-2">
            <span className="shrink-0 tnum text-muted">{new Date(e.time).toLocaleTimeString(locale())}</span>
            <span>{e.text}</span>
          </div>
        ))}
      </div>
    </Dialog>
  );
}
