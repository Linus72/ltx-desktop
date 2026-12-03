import { Plus, X } from "lucide-react";
import type { Position, TpLevel, TpLevelPreview } from "../../bindings";
import { t } from "../../lib/i18n";
import { fmtNum, fmtPct } from "../../lib/format";
import { NumberInput } from "../ui";
import type { TpRow } from "../../stores/orderForm";
import { signedUsd } from "./OrderHelp";

export const MAX_TPS = 5;

function evenSplit(n: number): string[] {
  const base = Math.floor(100 / n);
  return Array.from({ length: n }, (_, i) => String(i === 0 ? 100 - base * (n - 1) : base));
}

function withShares(rows: TpRow[]): TpRow[] {
  const shares = evenSplit(rows.length);
  return rows.map((r, i) => ({ ...r, pct: shares[i] ?? "0" }));
}

const filled = (s: string) => s.trim() !== "" && s !== ".";

export function tpPayload(rows: TpRow[]): { tp: string | null; tps: TpLevel[] | null } {
  const set = rows.filter((r) => filled(r.px));
  if (rows.length <= 1) return { tp: set[0]?.px ?? null, tps: null };
  return { tp: null, tps: set.map((r) => ({ px: r.px, pct: filled(r.pct) ? r.pct : "0" })) };
}

export function rowsFromPosition(p: Position): TpRow[] {
  if (p.tps.length > 1) return p.tps.map((x) => ({ px: x.px, pct: x.pct }));
  return [{ px: p.tp ?? "", pct: "100" }];
}

export function TpLevelsEditor({
  rows,
  onChange,
  rounded,
  allowMulti = true,
}: {
  rows: TpRow[];
  onChange: (rows: TpRow[]) => void;
  rounded?: string | null;
  allowMulti?: boolean;
}) {
  const multi = rows.length > 1;
  const total = rows.reduce((a, r) => a + (Number(r.pct) || 0), 0);
  const setRow = (i: number, patch: Partial<TpRow>) => onChange(rows.map((r, k) => (k === i ? { ...r, ...patch } : r)));
  const add = () => onChange(withShares([...rows, { px: "", pct: "" }]));
  const remove = (i: number) => {
    const next = rows.filter((_, k) => k !== i);
    onChange(next.length === 1 ? [{ px: next[0]?.px ?? "", pct: "100" }] : withShares(next));
  };
  const tone = total > 100 ? "text-short" : total < 100 ? "text-warning" : "text-muted";
  return (
    <div className="flex min-w-0 flex-col gap-1.5">
      {rows.map((r, i) => (
        <div key={i} className="flex items-start gap-1.5">
          <NumberInput
            className="min-w-0 flex-1"
            label={multi ? `TP ${i + 1}` : "TP"}
            value={r.px}
            onChange={(v) => setRow(i, { px: v })}
            rounded={multi ? undefined : rounded}
          />
          {multi && (
            <>
              <NumberInput className="w-[4.75rem] shrink-0" value={r.pct} onChange={(v) => setRow(i, { pct: v })} suffix="%" />
              <button
                type="button"
                aria-label={t("TP entfernen")}
                title={t("TP entfernen")}
                onClick={() => remove(i)}
                className="flex h-input w-4 shrink-0 items-center justify-center text-muted hover:text-short"
              >
                <X size={13} strokeWidth={1.75} />
              </button>
            </>
          )}
        </div>
      ))}
      {multi && !allowMulti && <span className="text-label text-warning">{t("Mehrere TPs gehen nur bei Market- und Limit-Orders.")}</span>}
      {(multi || (allowMulti && rows.length < MAX_TPS)) && (
        <div className="flex items-center justify-between gap-2 text-label">
          {allowMulti && rows.length < MAX_TPS ? (
            <button type="button" onClick={add} className="flex items-center gap-1 text-secondary hover:text-primary">
              <Plus size={12} strokeWidth={2} />
              {t("Weiterer TP")}
            </button>
          ) : (
            <span />
          )}
          {multi && (
            <span className={`tnum ${tone}`}>
              {total < 100 ? t("{pct} % verteilt, Rest ohne TP", { pct: String(total) }) : t("{pct} % verteilt", { pct: String(total) })}
            </span>
          )}
        </div>
      )}
    </div>
  );
}

export function TpLevelsList({ levels }: { levels: TpLevelPreview[] }) {
  return (
    <>
      {levels.map((l) => (
        <div key={`${l.px}-${l.pct}`} className="flex items-center justify-between gap-2 text-label">
          <span className="text-muted">
            {t("TP bei {px}", { px: fmtNum(l.px) })} · {fmtNum(l.pct)} %
          </span>
          <span className={`tnum ${l.pnl?.startsWith("-") ? "text-short" : "text-long"}`}>
            {signedUsd(l.pnl)}
            {l.roe != null && <span className="opacity-70"> ({fmtPct(l.roe, 1)})</span>}
          </span>
        </div>
      ))}
    </>
  );
}
