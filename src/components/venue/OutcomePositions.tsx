import type { OutcomePosition } from "../../bindings";
import { fmtNum } from "../../lib/format";
import { Empty } from "../ui";
import { t } from "../../lib/i18n";

export function OutcomePositions({ rows }: { rows: OutcomePosition[] }) {
  if (rows.length === 0) return <Empty>{t("Keine Outcome-Positionen.")}</Empty>;
  return (
    <div className="min-h-0 flex-1 overflow-auto">
      <div className="grid grid-cols-[1.6fr_1fr_100px_100px_110px_110px] gap-2 px-3 py-1 text-label text-muted hairline-b">
        <span>Outcome</span>
        <span>{t("Seite")}</span>
        <span className="text-right">{t("Anteile")}</span>
        <span className="text-right">{t("Preis")}</span>
        <span className="text-right">{t("Wert")}</span>
        <span className="text-right">{t("Einstand||cost")}</span>
      </div>
      {rows.map((p) => (
        <div key={p.token} className="grid grid-cols-[1.6fr_1fr_100px_100px_110px_110px] items-center gap-2 px-3 py-1.5 text-data hairline-b">
          <span className="truncate text-primary" title={p.token}>
            {p.title}
          </span>
          <span className="truncate text-secondary">{p.sideName}</span>
          <span className="text-right tnum">{fmtNum(p.size)}</span>
          <span className="text-right tnum">{fmtNum(p.px)}</span>
          <span className="text-right tnum">{p.value != null ? `$${fmtNum(p.value, 2)}` : "–"}</span>
          <span className="text-right tnum">{p.cost != null ? `$${fmtNum(p.cost, 2)}` : "–"}</span>
        </div>
      ))}
    </div>
  );
}
