import { useEffect, useState, type ReactNode } from "react";
import { ListChecks, Plus, ShieldCheck, Trash2 } from "lucide-react";
import type { RiskRules, RulesState } from "../../bindings";
import { errorText, ipc } from "../../lib/ipc";
import { fmtNum } from "../../lib/format";
import { useNotices } from "../../stores/notices";
import { useRisk } from "../../stores/risk";
import { Toggle } from "./kit";
import { Button, Dialog } from "../ui";

const DAYS = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
const ok = (title: string, body: string) => useNotices.getState().push({ level: "success", title, body });
const fail = (title: string, e: unknown) => useNotices.getState().push({ level: "error", title, body: errorText(e) });

function dt(ms: number) {
  return new Date(ms).toLocaleString("de-DE", { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" });
}

function Card({ title, icon: Icon, right, children }: { title: string; icon?: typeof ShieldCheck; right?: ReactNode; children: ReactNode }) {
  return (
    <section className="mb-4 flex flex-col gap-3 rounded-panel border border-hairline bg-panel p-4">
      <div className="flex items-center gap-2">
        {Icon && <Icon size={15} strokeWidth={1.75} className="text-accent" />}
        <h3 className="flex-1 text-data font-semibold text-primary">{title}</h3>
        {right}
      </div>
      {children}
    </section>
  );
}

function Chip({ value, onEdit }: { value: string; onEdit?: () => void }) {
  return (
    <button
      disabled={!onEdit}
      onClick={onEdit}
      className="shrink-0 rounded-full border border-hairline bg-elevated px-2.5 py-0.5 text-label tnum text-primary enabled:hover:border-accent"
    >
      {value}
    </button>
  );
}

interface RuleDef {
  name: string;
  desc: string;
  toggle?: keyof RiskRules;
  chip: (r: RiskRules) => string;
  fields?: { key: keyof RiskRules; label: string; kind: "num" | "int" | "text" | "bool" }[];
}

const RULES: RuleDef[] = [
  {
    name: "Festes Risiko pro Trade",
    desc: "Größe = Risiko / Abstand Einstieg zu Stop, abgerundet auf die Lot-Größe. Abgelehnt, wenn Margin oder Hebel nicht reichen.",
    toggle: "fixedRisk",
    chip: (r) => `${fmtNum(r.riskUsd)} USD = 1 R`,
    fields: [{ key: "riskUsd", label: "Risiko pro Trade (USD)", kind: "num" }],
  },
  {
    name: "Stop-Loss Pflicht",
    desc: "Ohne Stop wird nicht signiert. Der Stop liegt als TP/SL an der Börse; der letzte Stop einer Position bleibt stehen.",
    toggle: "requireStop",
    chip: () => "an der Börse",
  },
  {
    name: "Tagesverlust-Limit",
    desc: "Realisierter Verlust plus offenes Risiko. Bei Erreichen Sperre bis zum nächsten Handelstag, nur Reduce-only.",
    toggle: "dailyLoss",
    chip: (r) => `${fmtNum(r.dailyLossLimit)} ${r.dailyLossInR ? "R" : "USD"}`,
    fields: [
      { key: "dailyLossLimit", label: "Limit", kind: "num" },
      { key: "dailyLossInR", label: "in R statt USD", kind: "bool" },
    ],
  },
  {
    name: "Trades pro Tag",
    desc: "Neue Trades über dem Limit werden abgelehnt. Aufstocken und Reduzieren zählen nicht.",
    toggle: "maxTrades",
    chip: (r) => `max. ${r.maxTradesPerDay}`,
    fields: [{ key: "maxTradesPerDay", label: "Maximal", kind: "int" }],
  },
  {
    name: "Pause nach Verlustserie",
    desc: "Nach N Verlusten in Folge ist der Handel für die Pausenzeit gesperrt.",
    toggle: "lossStreak",
    chip: (r) => `${r.lossStreakMax} Verluste → ${r.lossStreakPauseMin} min`,
    fields: [
      { key: "lossStreakMax", label: "Verluste in Folge", kind: "int" },
      { key: "lossStreakPauseMin", label: "Pause (Minuten)", kind: "int" },
    ],
  },
  {
    name: "Maximaler Hebel",
    desc: "Orders mit höherem Hebel werden nicht signiert.",
    toggle: "maxLev",
    chip: (r) => `${r.maxLeverage}x`,
    fields: [{ key: "maxLeverage", label: "Hebel", kind: "int" }],
  },
  {
    name: "Handelszeiten",
    desc: "Neue Positionen nur in diesem Zeitfenster (Ortszeit) und an den gewählten Wochentagen.",
    toggle: "hours",
    chip: (r) => `${r.hoursStart}–${r.hoursEnd} · ${r.weekdays.length === 7 ? "täglich" : r.weekdays.map((d) => DAYS[d - 1]).join(" ")}`,
    fields: [
      { key: "hoursStart", label: "Von (HH:MM)", kind: "text" },
      { key: "hoursEnd", label: "Bis (HH:MM)", kind: "text" },
    ],
  },
  {
    name: "Tilt-Erkennung",
    desc: "Warnt bei größerer Position direkt nach Verlust, Wiedereinstieg unter 60 s nach Stop und Stop weiter weg. Optional mit Pause.",
    toggle: "tilt",
    chip: (r) => (r.tiltPause ? `Pause ${r.tiltPauseMin} min` : "nur Warnung"),
    fields: [
      { key: "tiltPause", label: "Mit Pause", kind: "bool" },
      { key: "tiltPauseMin", label: "Pause (Minuten)", kind: "int" },
    ],
  },
  {
    name: "Checkliste vor dem Trade",
    desc: "Order-Panel erst nach dem Abhaken frei, Reset nach jedem Trade.",
    toggle: "checklistOn",
    chip: (r) => `${r.checklist.length} Punkte`,
  },
  {
    name: "Beginn des Handelstags",
    desc: "Ab dieser Uhrzeit (Ortszeit) beginnt ein neuer Handelstag: Tageslimit, Zähler und Tagessperren setzen zurück.",
    chip: (r) => `${String(r.dayStartHour).padStart(2, "0")}:00 Uhr`,
    fields: [{ key: "dayStartHour", label: "Stunde (0–23)", kind: "int" }],
  },
];

function RuleEditor({ def, rules, onSave, onClose }: { def: RuleDef; rules: RiskRules; onSave: (r: RiskRules) => void; onClose: () => void }) {
  const [draft, setDraft] = useState<RiskRules>(rules);
  const [days, setDays] = useState<number[]>(rules.weekdays);
  return (
    <Dialog title={def.name} onClose={onClose} width={400}>
      <div className="flex flex-col gap-3">
        <p className="text-label text-muted">{def.desc}</p>
        {def.fields?.map((fd) =>
          fd.kind === "bool" ? (
            <label key={fd.key} className="flex items-center justify-between text-data text-secondary">
              {fd.label}
              <Toggle checked={Boolean(draft[fd.key])} onChange={(v) => setDraft({ ...draft, [fd.key]: v })} label={fd.label} />
            </label>
          ) : (
            <label key={fd.key} className="flex flex-col gap-1">
              <span className="text-label text-muted">{fd.label}</span>
              <input
                value={String(draft[fd.key] ?? "")}
                inputMode={fd.kind === "text" ? "text" : "decimal"}
                onChange={(e) => {
                  const v = e.target.value.replace(",", ".");
                  setDraft({ ...draft, [fd.key]: fd.kind === "int" ? Number(v.replace(/\D/g, "")) : v });
                }}
                className="h-input rounded-control border border-hairline bg-elevated px-2 text-data tnum text-primary outline-none focus:border-accent"
              />
            </label>
          ),
        )}
        {def.toggle === "hours" && (
          <div className="flex flex-wrap gap-1">
            {DAYS.map((d, i) => {
              const on = days.includes(i + 1);
              return (
                <button
                  key={d}
                  onClick={() => setDays(on ? days.filter((x) => x !== i + 1) : [...days, i + 1].sort())}
                  className={`h-7 w-9 rounded-control border text-label ${on ? "border-accent text-accent" : "border-hairline text-muted"}`}
                >
                  {d}
                </button>
              );
            })}
          </div>
        )}
        <p className="text-label text-muted">Verschärfungen gelten sofort, Lockerungen erst ab dem nächsten Handelstag.</p>
        <div className="flex justify-end gap-2">
          <Button variant="ghost" onClick={onClose}>
            Abbrechen
          </Button>
          <Button variant="primary" onClick={() => onSave({ ...draft, weekdays: days })}>
            Speichern
          </Button>
        </div>
      </div>
    </Dialog>
  );
}

function RuleList({ st, onSave }: { st: RulesState; onSave: (r: RiskRules) => void }) {
  const [edit, setEdit] = useState<RuleDef | null>(null);
  const r = st.active;
  const p = st.pending?.rules;
  return (
    <Card title="Regeln" icon={ShieldCheck}>
      {st.pending && (
        <div className="rounded-control border border-info/40 bg-info/10 px-3 py-2 text-label text-info">
          Lockerung vorgemerkt am {dt(st.pending.requestedAt)}, gilt ab {dt(st.pending.effectiveAt)}. Bis dahin gelten die strengeren Werte.
        </div>
      )}
      <div className="flex flex-col divide-y divide-hairline">
        {RULES.map((d) => {
          const pendingChip = p && d.chip(p) !== d.chip(r) ? d.chip(p) : null;
          const pendingOff = p && d.toggle && Boolean(r[d.toggle]) && !p[d.toggle];
          return (
            <div key={d.name} className="flex items-center gap-3 py-2.5">
              <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                <span className="text-data font-medium text-primary">{d.name}</span>
                <span className="text-label leading-4 text-muted">{d.desc}</span>
                {(pendingChip || pendingOff) && (
                  <span className="text-label text-info">Ab {dt(st.pending!.effectiveAt)}: {pendingOff ? "aus" : pendingChip}</span>
                )}
              </div>
              <Chip value={d.chip(r)} onEdit={d.fields ? () => setEdit(d) : undefined} />
              {d.toggle ? (
                <Toggle checked={Boolean(r[d.toggle])} onChange={(v) => onSave({ ...r, [d.toggle!]: v })} label={d.name} />
              ) : (
                <span className="w-9" />
              )}
            </div>
          );
        })}
      </div>
      {edit && (
        <RuleEditor
          def={edit}
          rules={r}
          onClose={() => setEdit(null)}
          onSave={(n) => {
            setEdit(null);
            onSave(n);
          }}
        />
      )}
    </Card>
  );
}

function ChecklistCard({ rules, onSave }: { rules: RiskRules; onSave: (r: RiskRules) => void }) {
  const status = useRisk((s) => s.status);
  const [text, setText] = useState("");
  const toggle = (i: number, v: boolean) => {
    if (!status) return;
    const next = status.checklist.map((c, j) => (j === i ? v : c.checked));
    void ipc.riskSetChecklist(next).then((s) => useRisk.setState({ status: s }));
  };
  return (
    <Card title="Checkliste" icon={ListChecks} right={<span className="text-label text-muted">{rules.checklistOn ? "aktiv" : "aus"}</span>}>
      <div className="flex flex-col gap-1">
        {rules.checklist.map((c, i) => (
          <div key={c} className="flex items-center gap-2 rounded-control px-1 py-1 hover:bg-hover">
            <input
              type="checkbox"
              checked={status?.checklist[i]?.checked ?? false}
              onChange={(e) => toggle(i, e.target.checked)}
              className="size-3.5 accent-(--color-accent)"
              aria-label={c}
            />
            <span className="flex-1 text-data text-secondary">{c}</span>
            <button
              title="Punkt entfernen (gilt ab dem nächsten Handelstag, wenn die Checkliste aktiv ist)"
              onClick={() => onSave({ ...rules, checklist: rules.checklist.filter((_, j) => j !== i) })}
              className="text-muted hover:text-short"
            >
              <Trash2 size={13} />
            </button>
          </div>
        ))}
      </div>
      <div className="flex gap-2">
        <input
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && text.trim()) {
              onSave({ ...rules, checklist: [...rules.checklist, text.trim()] });
              setText("");
            }
          }}
          placeholder="Neuer Punkt, Enter zum Hinzufügen"
          className="h-input min-w-0 flex-1 rounded-control border border-hairline bg-elevated px-2 text-data text-primary outline-none placeholder:text-muted focus:border-accent"
        />
        <Button
          variant="outline"
          disabled={!text.trim()}
          onClick={() => {
            onSave({ ...rules, checklist: [...rules.checklist, text.trim()] });
            setText("");
          }}
        >
          <Plus size={13} />
        </Button>
      </div>
    </Card>
  );
}


export function RiskRulesSection() {
  const status = useRisk((s) => s.status);
  const [st, setSt] = useState<RulesState | null>(null);
  useEffect(() => {
    void ipc.riskRules().then(setSt);
  }, [status]);
  const save = (r: RiskRules) =>
    void ipc
      .riskSetRules(r)
      .then((next) => {
        setSt(next);
        void useRisk.getState().load();
        ok("Regeln", next.pending ? `Gespeichert. Lockerungen gelten ab ${dt(next.pending.effectiveAt)}.` : "Gespeichert und sofort aktiv.");
      })
      .catch((e) => fail("Regeln", e));
  if (!st) return null;
  return (
    <>
      <RuleList st={st} onSave={save} />
      <ChecklistCard rules={st.active} onSave={save} />
    </>
  );
}
