import { useEffect, useMemo, useState } from "react";
import { Trash2 } from "lucide-react";
import type { CalendarEvent, EventKind, ExchangeSession, SessionsFile } from "../bindings";
import { Button, Empty, Segmented } from "../components/ui";
import { TextField } from "../components/venue/Field";
import { hoursText } from "../components/venue/HoursFlag";
import { errorText, ipc } from "../lib/ipc";
import { fmtDateTime } from "../lib/format";
import { useMarkets } from "../stores/markets";
import { useNav } from "../stores/nav";
import { useRisk } from "../stores/risk";
import { useVenue } from "../stores/venue";
import { t } from "../lib/i18n";

type Tab = "events" | "sessions";

export const KIND_LABEL: Record<EventKind, string> = { earnings: "Quartalszahlen", cpi: "CPI", fomc: "FOMC", other: "Sonstiges" };
const DAYS = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];

export function CalendarPage() {
  const [tab, setTab] = useState<Tab>("events");
  return (
    <div className="flex h-full min-h-0 flex-col gap-3 bg-panel p-3 ltx-desk">
      <Segmented
        className="w-96"
        options={[
          { id: "events", label: t("Terminkalender") },
          { id: "sessions", label: t("HIP-3-Handelszeiten") },
        ]}
        value={tab}
        onChange={setTab}
      />
      {tab === "events" ? <EventsTab /> : <SessionsTab />}
    </div>
  );
}

function useResolver() {
  const markets = useMarkets((s) => s.markets);
  return (text: string): string[] => {
    const out: string[] = [];
    for (const raw of text.split(",")) {
      const v = raw.trim();
      if (!v) continue;
      if (["alle", "all", "*"].includes(v.toLowerCase())) return [];
      const m = markets.find((x) => x.id === v || x.display.toLowerCase() === v.toLowerCase() || x.coin.toLowerCase() === v.toLowerCase());
      out.push(m ? m.id : v);
    }
    return out;
  };
}

function EventsTab() {
  const [events, setEvents] = useState<CalendarEvent[]>([]);
  const [msg, setMsg] = useState<string | null>(null);
  const [when, setWhen] = useState("");
  const [title, setTitle] = useState("");
  const [kind, setKind] = useState<EventKind>("other");
  const [markets, setMarkets] = useState("");
  const [showPast, setShowPast] = useState(false);
  const byId = useMarkets((s) => s.byId);
  const rules = useRisk((s) => s.status?.rules);
  const goSettings = useNav((s) => s.goSettings);
  const resolve = useResolver();

  useEffect(() => {
    ipc.calendarList().then(setEvents).catch((e) => setMsg(errorText(e)));
  }, []);

  const now = Date.now();
  const before = (rules?.newsBeforeMin ?? 0) * 60_000;
  const after = (rules?.newsAfterMin ?? 0) * 60_000;
  const shown = useMemo(() => events.filter((e) => showPast || e.time + after >= now), [events, showPast, after, now]);

  const add = async () => {
    const time = when ? new Date(when).getTime() : NaN;
    if (!Number.isFinite(time)) return setMsg(t("Zeit fehlt"));
    try {
      setEvents(await ipc.calendarAdd({ id: 0, time, title, kind, markets: resolve(markets) }));
      setTitle("");
      setMarkets("");
      setMsg(t("Termin angelegt"));
    } catch (e) {
      setMsg(errorText(e));
    }
  };

  const doImport = async () => {
    try {
      const r = await ipc.calendarImport();
      if (!r) return;
      setEvents(await ipc.calendarList());
      setMsg(
        `${t("{added} neu, {skipped} schon vorhanden", { added: r.added, skipped: r.skipped })}${
          r.errors.length ? ` · ${t("{count} Fehler: {list}", { count: r.errors.length, list: r.errors.slice(0, 3).join("; ") })}` : ""
        }`,
      );
    } catch (e) {
      setMsg(errorText(e));
    }
  };

  const remove = async (id: number) => {
    try {
      setEvents(await ipc.calendarDelete(id));
    } catch (e) {
      setMsg(errorText(e));
    }
  };

  return (
    <div className="flex min-h-0 flex-1 gap-3">
      <div className="flex w-80 shrink-0 flex-col gap-2">
        <div className="rounded-control border border-hairline p-2 text-data text-secondary">
          {rules?.newsLock
            ? rules.newsBlock
              ? t("Nachrichtensperre aktiv: {before} min vorher bis {after} min nachher, neue Positionen werden geblockt.", {
                  before: rules.newsBeforeMin,
                  after: rules.newsAfterMin,
                })
              : t("Nachrichtensperre aktiv: {before} min vorher bis {after} min nachher, nur Warnung.", {
                  before: rules.newsBeforeMin,
                  after: rules.newsAfterMin,
                })
            : t("Nachrichtensperre ist aus. Termine werden nur angezeigt.")}
          <button className="ml-1 text-accent hover:underline" onClick={() => goSettings("riskrules")}>
            {t("Regel einstellen")}
          </button>
        </div>
        <TextField label={t("Zeit (Ortszeit)")} type="datetime-local" value={when} onChange={setWhen} />
        <TextField label={t("Titel")} value={title} onChange={setTitle} placeholder={t("z. B. US CPI")} />
        <Segmented
          options={(Object.keys(KIND_LABEL) as EventKind[]).map((k) => ({ id: k, label: t(KIND_LABEL[k]) }))}
          value={kind}
          onChange={setKind}
        />
        <TextField label={t("Märkte")} value={markets} onChange={setMarkets} placeholder={t("leer = alle, sonst BTC, xyz:NVDA")} />
        <Button variant="primary" onClick={add}>
          {t("Termin anlegen")}
        </Button>
        <Button onClick={doImport}>{t("ICS oder CSV importieren")}</Button>
        <p className="text-label text-muted">
          {t(
            "ICS: VEVENT mit DTSTART, SUMMARY und CATEGORIES (Art oder Märkte). CSV mit Semikolon: zeit;titel;art;märkte. Zeit in UTC, z. B. 2026-12-18T13:30:00Z oder 2026-12-18 13:30. Märkte durch Komma getrennt, leer oder „alle“ für alle Märkte.",
          )}
        </p>
        {msg && <p className="text-data text-secondary">{msg}</p>}
      </div>
      <div className="flex min-w-0 flex-1 flex-col">
        <div className="flex h-8 items-center gap-3 px-2 text-data hairline-b">
          <span>{t("Termine")}</span>
          <label className="ml-auto flex items-center gap-1.5 text-label text-muted">
            <input type="checkbox" checked={showPast} onChange={(e) => setShowPast(e.target.checked)} />
            {t("Vergangene zeigen")}
          </label>
        </div>
        {shown.length === 0 ? (
          <Empty>{t("Keine Termine. Lege einen an oder importiere eine ICS- oder CSV-Datei.")}</Empty>
        ) : (
          <div className="min-h-0 flex-1 overflow-auto">
            {shown.map((e) => {
              const active = rules?.newsLock && now >= e.time - before && now <= e.time + after;
              const past = e.time + after < now;
              return (
                <div
                  key={e.id}
                  className={`grid grid-cols-[150px_1fr_110px_1fr_32px] items-center gap-2 px-2 py-1.5 text-data hairline-b ${past ? "text-muted" : ""}`}
                >
                  <span className="tnum">{fmtDateTime(e.time)}</span>
                  <span className="truncate text-primary">
                    {e.title}
                    {active && <span className="ml-2 text-label text-warning">{t("Sperre läuft")}</span>}
                  </span>
                  <span className="text-secondary">{t(KIND_LABEL[e.kind])}</span>
                  <span className="truncate text-secondary">{e.markets.length ? e.markets.map((m) => byId[m]?.display ?? m).join(", ") : t("alle Märkte")}</span>
                  <button className="text-muted hover:text-short" title={t("Löschen")} onClick={() => remove(e.id)}>
                    <Trash2 size={14} />
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}

const EMPTY_SESSION: ExchangeSession = { name: "", tz: "America/New_York", days: [1, 2, 3, 4, 5], open: "09:30", close: "16:00", holidays: [] };

function timeZones(): string[] {
  const f = (Intl as unknown as { supportedValuesOf?: (k: string) => string[] }).supportedValuesOf;
  return f ? f("timeZone") : [];
}

function SessionsTab() {
  const [file, setFile] = useState<SessionsFile | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const [q, setQ] = useState("");
  const hours = useVenue((s) => s.hours);
  const all = useMarkets((s) => s.markets);
  const hip3 = useMemo(() => all.filter((m) => m.kind === "perp" && m.dex !== "" && !m.delisted), [all]);
  const zones = useMemo(timeZones, []);

  useEffect(() => {
    ipc.sessionsGet().then(setFile).catch((e) => setMsg(errorText(e)));
  }, []);

  if (!file) return <Empty>{msg ?? t("Lade…")}</Empty>;

  const setSession = (i: number, patch: Partial<ExchangeSession>) =>
    setFile({ ...file, sessions: file.sessions.map((s, j) => (j === i ? { ...s, ...patch } : s)) });

  const save = async () => {
    try {
      setFile(await ipc.sessionsSave(file));
      await useVenue.getState().load();
      setMsg(t("Gespeichert in hip3_sessions.json"));
    } catch (e) {
      setMsg(errorText(e));
    }
  };

  const needle = q.trim().toLowerCase();
  const list = hip3.filter((m) => !needle || m.display.toLowerCase().includes(needle) || m.dex.toLowerCase().includes(needle));

  return (
    <div className="flex min-h-0 flex-1 gap-3">
      <div className="flex w-[460px] shrink-0 flex-col gap-2 overflow-auto">
        <p className="text-label text-muted">
          {t(
            "Handelszeiten der Referenzmärkte trägst du selbst ein. LTX erfindet keine Sitzungen, Zuordnungen oder Feiertage. Zeiten gelten in der Zeitzone der Sitzung, Sommerzeit wird automatisch berücksichtigt.",
          )}
        </p>
        <datalist id="ltx-tz">
          {zones.map((z) => (
            <option key={z} value={z} />
          ))}
        </datalist>
        {file.sessions.map((s, i) => (
          <div key={i} className="flex flex-col gap-1.5 rounded-control border border-hairline p-2">
            <div className="flex gap-2">
              <TextField className="flex-1" label="Name" value={s.name} onChange={(v) => setSession(i, { name: v })} placeholder={t("z. B. NYSE")} />
              <button
                className="text-muted hover:text-short"
                title={t("Sitzung entfernen")}
                onClick={() => {
                  const markets = Object.fromEntries(Object.entries(file.markets).filter(([, v]) => v !== s.name));
                  setFile({ ...file, sessions: file.sessions.filter((_, j) => j !== i), markets });
                }}
              >
                <Trash2 size={14} />
              </button>
            </div>
            <TextField label={t("Zeitzone")} list="ltx-tz" value={s.tz} onChange={(v) => setSession(i, { tz: v })} />
            <div className="flex gap-2">
              <TextField className="flex-1" label={t("Öffnet")} value={s.open} onChange={(v) => setSession(i, { open: v })} placeholder="HH:MM" />
              <TextField className="flex-1" label={t("Schließt")} value={s.close} onChange={(v) => setSession(i, { close: v })} placeholder="HH:MM" />
            </div>
            <div className="flex gap-1">
              {DAYS.map((d, k) => {
                const on = s.days.includes(k + 1);
                return (
                  <button
                    key={d}
                    onClick={() => setSession(i, { days: on ? s.days.filter((x) => x !== k + 1) : [...s.days, k + 1].sort() })}
                    className={`h-7 flex-1 rounded-control text-label ${on ? "bg-accent text-accent-on" : "bg-elevated text-secondary"}`}
                  >
                    {t(d)}
                  </button>
                );
              })}
            </div>
            <label className="flex flex-col gap-1">
              <span className="text-label text-muted">{t("Feiertage (JJJJ-MM-TT, durch Komma oder Zeile getrennt)")}</span>
              <HolidayInput key={s.holidays.join(",")} value={s.holidays} onChange={(holidays) => setSession(i, { holidays })} />
            </label>
          </div>
        ))}
        <div className="flex gap-2">
          <Button onClick={() => setFile({ ...file, sessions: [...file.sessions, { ...EMPTY_SESSION }] })}>{t("Sitzung hinzufügen")}</Button>
          <Button variant="primary" onClick={save}>
            {t("Speichern")}
          </Button>
        </div>
        {msg && <p className="text-data text-secondary">{msg}</p>}
      </div>
      <div className="flex min-w-0 flex-1 flex-col">
        <div className="flex h-8 items-center gap-3 px-2 text-data hairline-b">
          <span>{t("HIP-3-Märkte")}</span>
          <input
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder={t("Filtern")}
            className="ml-auto h-6 w-48 rounded-control border border-hairline bg-elevated px-2 text-data outline-none focus:border-accent"
          />
        </div>
        {list.length === 0 ? (
          <Empty>{t("Keine HIP-3-Märkte im aktuellen Netz.")}</Empty>
        ) : (
          <div className="min-h-0 flex-1 overflow-auto">
            {list.map((m) => {
              const h = hours[m.id];
              return (
                <div key={m.id} className="grid grid-cols-[1fr_180px_1.4fr] items-center gap-2 px-2 py-1 text-data hairline-b">
                  <span className="truncate text-primary">{m.display}</span>
                  <select
                    value={file.markets[m.id] ?? ""}
                    onChange={(e) => setFile({ ...file, markets: { ...file.markets, [m.id]: e.target.value } })}
                    className="h-7 rounded-control border border-hairline bg-elevated px-1 text-data outline-none"
                  >
                    <option value="">{t("keine Sitzung")}</option>
                    {file.sessions
                      .filter((s) => s.name.trim())
                      .map((s) => (
                        <option key={s.name} value={s.name}>
                          {s.name}
                        </option>
                      ))}
                  </select>
                  <span className={`truncate text-label ${h && (h.open === false || h.error) ? "text-warning" : "text-muted"}`} title={h ? hoursText(h) : ""}>
                    {h ? hoursText(h) : file.markets[m.id] ? t("Nach dem Speichern sichtbar") : ""}
                  </span>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}

function HolidayInput({ value, onChange }: { value: string[]; onChange: (v: string[]) => void }) {
  const [text, setText] = useState(value.join(", "));
  const commit = () =>
    onChange(
      text
        .split(/[\s,;]+/)
        .map((x) => x.trim())
        .filter(Boolean),
    );
  return (
    <textarea
      rows={2}
      value={text}
      onChange={(e) => setText(e.target.value)}
      onBlur={commit}
      className="rounded-control border border-hairline bg-elevated px-2 py-1 text-data outline-none focus:border-accent"
    />
  );
}
