import { useMemo, useState } from "react";
import { Lock } from "lucide-react";
import type { OutcomeRow } from "../bindings";
import { Button, Empty, Row, Segmented } from "../components/ui";
import { OutcomePositions } from "../components/venue/OutcomePositions";
import { useOutcomes } from "../components/venue/useOutcomes";
import { fmtCompact, fmtDateTime, fmtNum, fmtPct } from "../lib/format";
import { t } from "../lib/i18n";

function expiryText(r: OutcomeRow): string {
  return r.expiry != null ? fmtDateTime(r.expiry) : t("ohne Angabe");
}

export function OutcomesPage() {
  const { book, err } = useOutcomes();
  const [sel, setSel] = useState<number | null>(null);
  const [q, setQ] = useState("");
  const rows = useMemo(() => {
    const n = q.trim().toLowerCase();
    return (book?.rows ?? []).filter((r) => !n || r.title.toLowerCase().includes(n));
  }, [book, q]);
  const current = rows.find((r) => r.outcome === sel) ?? null;

  if (!book) return <Empty>{err ?? t("Lade Outcome-Märkte…")}</Empty>;

  return (
    <div className="flex h-full min-h-0 flex-col gap-3 bg-panel p-3 ltx-desk">
      <div className="flex min-h-0 flex-1 gap-3">
        <div className="flex min-w-0 flex-1 flex-col">
          <div className="flex h-8 items-center gap-3 px-2 text-data hairline-b">
            <span>{t("Outcome-Märkte")}</span>
            <span className="text-label text-muted">{t("Preis der Seite = implizite Wahrscheinlichkeit, Gegenseite als 1 − Preis abgeleitet (≈)")}</span>
            <input
              value={q}
              onChange={(e) => setQ(e.target.value)}
              placeholder={t("Suchen")}
              className="ml-auto h-6 w-48 rounded-control border border-hairline bg-elevated px-2 text-data outline-none focus:border-accent"
            />
          </div>
          {rows.length === 0 ? (
            <Empty>{t("Keine Outcome-Märkte im aktuellen Netz.")}</Empty>
          ) : (
            <div className="min-h-0 flex-1 overflow-auto">
              <div className="grid grid-cols-[2fr_150px_1fr_1fr_100px] gap-2 px-2 py-1 text-label text-muted hairline-b">
                <span>{t("Frage")}</span>
                <span>{t("Fälligkeit (Ortszeit)")}</span>
                <span>{t("Seite")}</span>
                <span>{t("Gegenseite")}</span>
                <span className="text-right">{t("24h Volumen")}</span>
              </div>
              {rows.map((r) => {
                const [a, b] = r.sides;
                return (
                  <button
                    key={r.outcome}
                    onClick={() => setSel(r.outcome)}
                    className={`grid w-full grid-cols-[2fr_150px_1fr_1fr_100px] items-center gap-2 px-2 py-1.5 text-left text-data hairline-b hover:bg-hover ${sel === r.outcome ? "bg-hover" : ""}`}
                  >
                    <span className="truncate text-primary">{r.title}</span>
                    <span className="tnum text-secondary">{expiryText(r)}</span>
                    <span className="truncate">
                      {a?.name} <span className="tnum text-long">{fmtPct(a?.probPct, 1, false)}</span>
                    </span>
                    <span className="truncate text-secondary">
                      {b?.name} <span className="tnum">≈ {fmtPct(b?.probPct, 1, false)}</span>
                    </span>
                    <span className="text-right tnum">{fmtCompact(r.volume, "$")}</span>
                  </button>
                );
              })}
            </div>
          )}
        </div>
        <ReadOnlyTicket key={current?.outcome ?? -1} row={current} note={book.note} />
      </div>
      <div className="flex h-56 shrink-0 flex-col">
        <div className="flex h-8 items-center px-2 text-data hairline-b">{t("Outcome-Positionen")}</div>
        <OutcomePositions rows={book.positions} />
      </div>
    </div>
  );
}

function ReadOnlyTicket({ row, note }: { row: OutcomeRow | null; note: string }) {
  const [side, setSide] = useState("0");
  if (!row) return <div className="flex w-80 shrink-0 items-center justify-center text-data text-muted">{t("Outcome wählen")}</div>;
  const s = row.sides[Number(side)] ?? row.sides[0];
  return (
    <div className="flex w-80 shrink-0 flex-col gap-2 rounded-control border border-hairline p-3">
      <span className="text-data text-primary">{row.title}</span>
      <Segmented options={row.sides.map((x, i) => ({ id: String(i), label: x.name }))} value={side} onChange={setSide} />
      <Row label={t("Preis")} value={s?.px != null ? `${fmtNum(s.px)} ${row.quote}` : "–"} />
      <Row label={t("Wahrscheinlichkeit")} value={`${s?.derived ? "≈ " : ""}${fmtPct(s?.probPct, 1, false)}`} />
      <Row label={t("Fälligkeit")} value={expiryText(row)} />
      <Row label="Token" value={s?.coin ?? "–"} />
      <Row label={t("Hebel / Liquidation")} value={t("keiner")} />
      <Button variant="primary" disabled className="mt-2">
        <Lock size={14} /> {t("Senden gesperrt")}
      </Button>
      <p className="text-label text-muted">{note}</p>
    </div>
  );
}
