import type { MarketHours } from "../../bindings";
import { fmtDateTime, fmtPct } from "../../lib/format";
import { useVenue } from "../../stores/venue";
import { t } from "../../lib/i18n";

const SOON_MS = 24 * 3_600_000;

function gapSoon(h: MarketHours): boolean {
  if (!h.weekendGap || h.gapFrom == null) return false;
  return h.open === false || h.gapFrom - Date.now() < SOON_MS;
}

export function hoursText(h: MarketHours): string {
  if (h.error) return t("Sitzung {session}: {error}", { session: h.session ?? "", error: h.error });
  const parts: string[] = [];
  const session = String(h.session);
  if (h.open)
    parts.push(
      h.nextClose
        ? t("Referenzmarkt ({session}) offen bis {time}", { session, time: fmtDateTime(h.nextClose) })
        : t("Referenzmarkt ({session}) offen", { session }),
    );
  else
    parts.push(
      h.nextOpen
        ? t("Referenzmarkt ({session}) geschlossen, öffnet {time}", { session, time: fmtDateTime(h.nextOpen) })
        : t("Referenzmarkt ({session}) geschlossen", { session }),
    );
  if (h.markOraclePct != null) parts.push(`Mark–Oracle ${fmtPct(h.markOraclePct, 3)}`);
  if (gapSoon(h) && h.gapFrom != null && h.gapUntil != null)
    parts.push(
      t("Wochenend-Lücke {from} bis {until}: Der Preis kann beim Öffnen springen, Stops greifen dann zum Sprungpreis.", {
        from: fmtDateTime(h.gapFrom),
        until: fmtDateTime(h.gapUntil),
      }),
    );
  return parts.join(" · ");
}

export function HoursFlag({ id }: { id: string }) {
  const h = useVenue((s) => s.hours[id]);
  if (!h) return null;
  if (h.error)
    return (
      <span title={hoursText(h)} className="rounded-control bg-elevated px-1 text-[10px] leading-4 text-warning">
        {t("Sitzung?")}
      </span>
    );
  return (
    <>
      {h.open === false && (
        <span title={hoursText(h)} className="rounded-control bg-elevated px-1 text-[10px] leading-4 text-warning">
          {t("Ref. geschlossen")}
        </span>
      )}
      {h.open !== false && gapSoon(h) && (
        <span title={hoursText(h)} className="rounded-control bg-elevated px-1 text-[10px] leading-4 text-warning">
          {t("Wochenende")}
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
      <span className="text-label text-muted">{t("Referenzmarkt · Mark–Oracle")}</span>
      <span className={`text-data tnum ${closed || gapSoon(h) ? "text-warning" : ""}`}>
        {h.error ? t("Sitzung fehlerhaft") : h.open ? t("offen") : t("geschlossen")}
        {gapSoon(h) && !h.error ? ` · ${t("Wochenend-Lücke")}` : ""}
        <span className="text-secondary"> · {fmtPct(h.markOraclePct, 3)}</span>
      </span>
    </div>
  );
}
