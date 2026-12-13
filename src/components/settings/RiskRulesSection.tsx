import { useEffect, useState, type ReactNode } from "react";
import { ListChecks, Plus, ShieldCheck, Trash2 } from "lucide-react";
import type { RiskRules, RulesState } from "../../bindings";
import { errorText, ipc } from "../../lib/ipc";
import { fmtNum } from "../../lib/format";
import { locale, t } from "../../lib/i18n";
import { useNotices } from "../../stores/notices";
import { useRisk } from "../../stores/risk";
import { Toggle } from "./kit";
import { Button, Dialog } from "../ui";

const DAYS = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
const ok = (title: string, body: string) => useNotices.getState().push({ level: "success", title, body });
const fail = (title: string, e: unknown) => useNotices.getState().push({ level: "error", title, body: errorText(e) });

function dt(ms: number) {
  return new Date(ms).toLocaleString(locale(), { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" });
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
    chip: () => t("an der Börse"),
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
    chip: (r) => t("max. {n}", { n: r.maxTradesPerDay }),
    fields: [{ key: "maxTradesPerDay", label: "Maximal", kind: "int" }],
  },
  {
    name: "Pause nach Verlustserie",
    desc: "Nach N Verlusten in Folge ist der Handel für die Pausenzeit gesperrt.",
    toggle: "lossStreak",
    chip: (r) => t("{n} Verluste → {m} min", { n: r.lossStreakMax, m: r.lossStreakPauseMin }),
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
    chip: (r) => `${r.hoursStart}–${r.hoursEnd} · ${r.weekdays.length === 7 ? t("täglich") : r.weekdays.map((d) => t(DAYS[d - 1] ?? "")).join(" ")}`,
    fields: [
      { key: "hoursStart", label: "Von (HH:MM)", kind: "text" },
      { key: "hoursEnd", label: "Bis (HH:MM)", kind: "text" },
    ],
  },
  {
    name: "Nachrichtensperre",
    desc: "Keine neuen Positionen kurz vor und nach Terminen aus dem Kalender in den betroffenen Märkten. Reduzieren bleibt erlaubt.",
    toggle: "newsLock",
    chip: (r) => t("{before} min vorher, {after} min nachher · {mode}", { before: r.newsBeforeMin, after: r.newsAfterMin, mode: r.newsBlock ? t("blocken") : t("warnen") }),
    fields: [
      { key: "newsBeforeMin", label: "Minuten vorher", kind: "int" },
      { key: "newsAfterMin", label: "Minuten nachher", kind: "int" },
      { key: "newsBlock", label: "Blocken statt warnen", kind: "bool" },
    ],
  },
  {
    name: "Korreliertes Gesamtrisiko",
    desc: "Zählt das Risiko aller offenen Positionen, die in Risikorichtung mindestens so stark mit dem neuen Markt korrelieren (1-h-Kerzen, 30 Tage), plus das neue Risiko.",
    toggle: "corrRisk",
    chip: (r) => t("ab {threshold} · max. {max} R · {mode}", { threshold: fmtNum(r.corrThreshold), max: fmtNum(r.corrMaxR), mode: r.corrBlock ? t("blocken") : t("warnen") }),
    fields: [
      { key: "corrThreshold", label: "Korrelation ab", kind: "num" },
      { key: "corrMaxR", label: "Maximal (R)", kind: "num" },
      { key: "corrBlock", label: "Blocken statt warnen", kind: "bool" },
    ],
  },
  {
    name: "Tilt-Erkennung",
    desc: "Warnt bei größerer Position direkt nach Verlust, Wiedereinstieg unter 60 s nach Stop und Stop weiter weg. Optional mit Pause.",
    toggle: "tilt",
    chip: (r) => (r.tiltPause ? t("Pause {n} min", { n: r.tiltPauseMin }) : t("nur Warnung")),
    fields: [
      { key: "tiltPause", label: "Mit Pause", kind: "bool" },
      { key: "tiltPauseMin", label: "Pause (Minuten)", kind: "int" },
    ],
  },
  {
    name: "Checkliste vor dem Trade",
    desc: "Order-Panel erst nach dem Abhaken frei, Reset nach jedem Trade.",
    toggle: "checklistOn",
    chip: (r) => t("{n} Punkte", { n: r.checklist.length }),
  },
  {
    name: "Änderungssperre",
    desc: "Lockerungen und abgeschaltete Regeln gelten erst ab dem nächsten Handelstag, Verschärfungen sofort. Schützt vor spontanen Entscheidungen nach einem Verlust. Das Ausschalten gilt selbst erst ab dem nächsten Handelstag.",
    toggle: "changeLock",
    chip: (r) => (r.changeLock ? t("bis zum nächsten Handelstag") : t("sofort")),
  },
  {
    name: "Beginn des Handelstags",
    desc: "Ab dieser Uhrzeit (Ortszeit) beginnt ein neuer Handelstag: Tageslimit, Zähler und Tagessperren setzen zurück.",
    chip: (r) => t("{time} Uhr", { time: `${String(r.dayStartHour).padStart(2, "0")}:00` }),
    fields: [{ key: "dayStartHour", label: "Stunde (0–23)", kind: "int" }],
  },
];

function RuleEditor({ def, rules, onSave, onClose }: { def: RuleDef; rules: RiskRules; onSave: (r: RiskRules) => void; onClose: () => void }) {
  const [draft, setDraft] = useState<RiskRules>(rules);
  const [days, setDays] = useState<number[]>(rules.weekdays);
  return (
    <Dialog title={t(def.name)} onClose={onClose} width={400}>
      <div className="flex flex-col gap-3">
        <p className="text-label text-muted">{t(def.desc)}</p>
        {def.fields?.map((fd) =>
          fd.kind === "bool" ? (
            <label key={fd.key} className="flex items-center justify-between text-data text-secondary">
              {t(fd.label)}
              <Toggle checked={Boolean(draft[fd.key])} onChange={(v) => setDraft({ ...draft, [fd.key]: v })} label={t(fd.label)} />
            </label>
          ) : (
            <label key={fd.key} className="flex flex-col gap-1">
              <span className="text-label text-muted">{t(fd.label)}</span>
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
                  {t(d)}
                </button>
              );
            })}
          </div>
        )}
        <p className="text-label text-muted">
          {rules.changeLock ? t("Verschärfungen gelten sofort, Lockerungen erst ab dem nächsten Handelstag.") : t("Änderungen gelten sofort.")}
        </p>
        <div className="flex justify-end gap-2">
          <Button variant="ghost" onClick={onClose}>
            {t("Abbrechen")}
          </Button>
          <Button variant="primary" onClick={() => onSave({ ...draft, weekdays: days })}>
            {t("Speichern")}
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
    <Card title={t("Regeln")} icon={ShieldCheck}>
      <p className="text-label leading-4 text-muted">
        {t("Alle Regeln sind freiwillig und ab Werk aus. Schalte nur ein, was dir beim Handeln hilft. Die festen Risikolimits unter Risikolimits gelten unabhängig davon.")}
      </p>
      {st.pending && (
        <div className="rounded-control border border-info/40 bg-info/10 px-3 py-2 text-label text-info">
          {t("Lockerung vorgemerkt am {requested}, gilt ab {effective}. Bis dahin gelten die strengeren Werte.", {
            requested: dt(st.pending.requestedAt),
            effective: dt(st.pending.effectiveAt),
          })}
        </div>
      )}
      <div className="flex flex-col divide-y divide-hairline">
        {RULES.map((d) => {
          const pendingChip = p && d.chip(p) !== d.chip(r) ? d.chip(p) : null;
          const pendingOff = p && d.toggle && Boolean(r[d.toggle]) && !p[d.toggle];
          return (
            <div key={d.name} className="flex items-center gap-3 py-2.5">
              <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                <span className="text-data font-medium text-primary">{t(d.name)}</span>
                <span className="text-label leading-4 text-muted">{t(d.desc)}</span>
                {(pendingChip || pendingOff) && (
                  <span className="text-label text-info">
                    {pendingOff
                      ? t("Ab {date}: aus", { date: dt(st.pending!.effectiveAt) })
                      : t("Ab {date}: {value}", { date: dt(st.pending!.effectiveAt), value: pendingChip ?? "" })}
                  </span>
                )}
              </div>
              <Chip value={d.chip(r)} onEdit={d.fields ? () => setEdit(d) : undefined} />
              {d.toggle ? (
                <Toggle checked={Boolean(r[d.toggle])} onChange={(v) => onSave({ ...r, [d.toggle!]: v })} label={t(d.name)} />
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
    <Card title={t("Checkliste")} icon={ListChecks} right={<span className="text-label text-muted">{rules.checklistOn ? t("aktiv") : t("aus")}</span>}>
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
              title={t("Punkt entfernen (gilt ab dem nächsten Handelstag, wenn die Checkliste aktiv ist)")}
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
          placeholder={t("Neuer Punkt, Enter zum Hinzufügen")}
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
        ok(
          t("Regeln"),
          next.pending ? t("Gespeichert. Lockerungen gelten ab {date}.", { date: dt(next.pending.effectiveAt) }) : t("Gespeichert und sofort aktiv."),
        );
      })
      .catch((e) => fail(t("Regeln"), e));
  if (!st) return null;
  return (
    <>
      <RuleList st={st} onSave={save} />
      <ChecklistCard rules={st.active} onSave={save} />
    </>
  );
}
