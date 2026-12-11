import type { MarketHours } from "../../bindings";
import { fmtDateTime, fmtPct } from "../../lib/format";
import { useVenue } from "../../stores/venue";

const SOON_MS = 24 * 3_600_000;

function gapSoon(h: MarketHours): boolean {
  if (!h.weekendGap || h.gapFrom == null) return false;
  return h.open === false || h.gapFrom - Date.now() < SOON_MS;
}

export function hoursText(h: MarketHours): string {
  if (h.error) return `Sitzung ${h.session ?? ""}: ${h.error}`;
  const parts: string[] = [];
  if (h.open) parts.push(`Referenzmarkt (${h.session}) offen${h.nextClose ? ` bis ${fmtDateTime(h.nextClose)}` : ""}`);
  else parts.push(`Referenzmarkt (${h.session}) geschlossen${h.nextOpen ? `, öffnet ${fmtDateTime(h.nextOpen)}` : ""}`);
  if (h.markOraclePct != null) parts.push(`Mark–Oracle ${fmtPct(h.markOraclePct, 3)}`);
  if (gapSoon(h) && h.gapFrom != null && h.gapUntil != null)
    parts.push(`Wochenend-Lücke ${fmtDateTime(h.gapFrom)} bis ${fmtDateTime(h.gapUntil)}: Der Preis kann beim Öffnen springen, Stops greifen dann zum Sprungpreis.`);
  return parts.join(" · ");
}

export function HoursFlag({ id }: { id: string }) {
  const h = useVenue((s) => s.hours[id]);
  if (!h) return null;
  if (h.error)
    return (
      <span title={hoursText(h)} className="rounded-control bg-elevated px-1 text-[10px] leading-4 text-warning">
        Sitzung?
      </span>
    );
  return (
    <>
      {h.open === false && (
        <span title={hoursText(h)} className="rounded-control bg-elevated px-1 text-[10px] leading-4 text-warning">
          Ref. geschlossen
        </span>
      )}
      {h.open !== false && gapSoon(h) && (
        <span title={hoursText(h)} className="rounded-control bg-elevated px-1 text-[10px] leading-4 text-warning">
          Wochenende
        </span>
      )}
    </>
  );
}

export function SessionStat({ id }: { id: string }) {
  const h = useVenue((s) => s.hours[id]);
  if (!h) return null;
  const closed = h.open === false || !!h.error;
  return (
    <div className="flex flex-col justify-center gap-0.5" title={hoursText(h)}>
      <span className="text-label text-muted">Referenzmarkt · Mark–Oracle</span>
      <span className={`text-data tnum ${closed || gapSoon(h) ? "text-warning" : ""}`}>
        {h.error ? "Sitzung fehlerhaft" : h.open ? "offen" : "geschlossen"}
        {gapSoon(h) && !h.error ? " · Wochenend-Lücke" : ""}
        <span className="text-secondary"> · {fmtPct(h.markOraclePct, 3)}</span>
      </span>
    </div>
  );
}
