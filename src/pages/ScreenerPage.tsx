import { HoursFlag } from "../components/venue/HoursFlag";
import { useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { ArrowDown, ArrowUp, Bell, BellOff, Plus, Trash2 } from "lucide-react";
import type { CmpOp, ScreenerCol, ScreenerCond, ScreenerFilter, ScreenerRow } from "../bindings";
import { ipc } from "../lib/ipc";
import { act } from "../lib/actions";
import { fmtCompact, fmtNum, fmtPct, signClass } from "../lib/format";
import { useNav } from "../stores/nav";
import { useTrade } from "../stores/trade";
import { Button, NumberInput } from "../components/ui";
import { t } from "../lib/i18n";

type Key = ScreenerCol | "name";

const COLS: { k: Key; label: string; pct?: boolean; signed?: boolean; usd?: boolean; dp?: number }[] = [
  { k: "name", label: "Markt" },
  { k: "px", label: "Preis" },
  { k: "chg5m", label: "5 min", pct: true, signed: true },
  { k: "chg1h", label: "1 h", pct: true, signed: true },
  { k: "chg24h", label: "24 h", pct: true, signed: true },
  { k: "vol24h", label: "Vol. 24 h", usd: true },
  { k: "relVol", label: "rel. Vol.", dp: 2 },
  { k: "funding", label: "Funding/h", pct: true, signed: true, dp: 4 },
  { k: "fundingPred", label: "vorh.", pct: true, signed: true, dp: 4 },
  { k: "oiUsd", label: "OI", usd: true },
  { k: "oiChg1h", label: "OI 1 h", pct: true, signed: true },
  { k: "distHighPct", label: "zum Hoch", pct: true },
  { k: "distLowPct", label: "zum Tief", pct: true },
  { k: "markOraclePct", label: "Mark/Oracle", pct: true, signed: true, dp: 3 },
  { k: "maxLev", label: "Hebel" },
];

const GRID = "grid-cols-[minmax(150px,1.4fr)_repeat(14,minmax(64px,1fr))]";

const COND_COLS: { id: ScreenerCol; label: string }[] = [
  { id: "chg5m", label: "Änderung 5 min %" },
  { id: "chg1h", label: "Änderung 1 h %" },
  { id: "chg24h", label: "Änderung 24 h %" },
  { id: "vol24h", label: "Volumen 24 h USD" },
  { id: "relVol", label: "Relatives Volumen" },
  { id: "funding", label: "Funding %/h" },
  { id: "fundingAbs", label: "|Funding| %/h" },
  { id: "fundingPred", label: "Funding vorhergesagt %/h" },
  { id: "oiUsd", label: "OI USD" },
  { id: "oiChg1h", label: "OI-Änderung 1 h %" },
  { id: "distHighPct", label: "Abstand zum Hoch %" },
  { id: "distLowPct", label: "Abstand zum Tief %" },
  { id: "markOraclePct", label: "Mark/Oracle %" },
  { id: "maxLev", label: "Max. Hebel" },
  { id: "breakout", label: "Ausbruch (1 = ja)" },
  { id: "new", label: "Neu (1 = ja)" },
];

const OPS: { id: CmpOp; label: string }[] = [
  { id: "gte", label: "≥" },
  { id: "gt", label: ">" },
  { id: "lte", label: "≤" },
  { id: "lt", label: "<" },
];

function num(r: ScreenerRow, k: Key): number | string {
  if (k === "name") return r.display;
  if (k === "maxLev") return r.maxLev ?? -Infinity;
  if (k === "new" || k === "breakout" || k === "fundingAbs") return 0;
  const v = r[k as keyof ScreenerRow];
  return typeof v === "string" ? Number(v) : -Infinity;
}

function cell(r: ScreenerRow, c: (typeof COLS)[number]) {
  if (c.k === "name")
    return (
      <span className="flex items-center gap-1.5 truncate">
        <span className="truncate text-primary">{r.display}</span>
        {r.dex && <span className="text-label text-muted">{r.dex}</span>}
        {r.kind === "spot" && <span className="text-label text-muted">Spot</span>}
        <HoursFlag id={r.marketId} />
        {r.isNew && <span className="text-label text-accent">{t("NEU")}</span>}
        {r.breakout && <span className="text-label text-warning">{t("Ausbruch")}</span>}
      </span>
    );
  if (c.k === "maxLev") return <span className="text-right">{r.maxLev ? `${r.maxLev}x` : "–"}</span>;
  const v = r[c.k as keyof ScreenerRow] as string | null;
  if (v == null) return <span className="text-right text-muted">–</span>;
  if (c.usd) return <span className="text-right">{fmtCompact(v, "$")}</span>;
  if (c.pct) return <span className={`text-right ${c.signed ? signClass(v) : ""}`}>{fmtPct(v, c.dp ?? 2, c.signed ?? false)}</span>;
  return <span className="text-right">{fmtNum(v, c.dp)}</span>;
}

export function ScreenerPage() {
  const [rows, setRows] = useState<Map<string, ScreenerRow>>(new Map());
  const [hits, setHits] = useState<Map<number, string[]>>(new Map());
  const [info, setInfo] = useState({ candles: 0, markets: 0 });
  const [filters, setFilters] = useState<ScreenerFilter[]>([]);
  const [active, setActive] = useState<number | null>(null);
  const [edit, setEdit] = useState<ScreenerFilter | null>(null);
  const [sort, setSort] = useState<{ k: Key; desc: boolean }>({ k: "vol24h", desc: true });
  const listRef = useRef<HTMLDivElement>(null);
  const go = useNav((s) => s.go);
  const setMarket = useTrade((s) => s.setMarket);

  useEffect(() => {
    void ipc.screenerFilters().then(setFilters).catch(() => setFilters([]));
    void ipc.screenerOpen((b) => {
      setRows((prev) => {
        const next = b.full ? new Map<string, ScreenerRow>() : new Map(prev);
        for (const r of b.rows) next.set(r.marketId, r);
        for (const id of b.removed) next.delete(id);
        return next;
      });
      if (b.hits.length)
        setHits((prev) => {
          const next = new Map(prev);
          for (const h of b.hits) next.set(h.id, h.markets);
          return next;
        });
      setInfo({ candles: b.candlesLoaded, markets: b.markets });
    });
    return () => void ipc.screenerClose();
  }, []);

  const list = useMemo(() => {
    let all = [...rows.values()];
    if (active != null) {
      const set = new Set(hits.get(active) ?? []);
      all = all.filter((r) => set.has(r.marketId));
    }
    const dir = sort.desc ? -1 : 1;
    return all.sort((a, b) => {
      const va = num(a, sort.k);
      const vb = num(b, sort.k);
      return (typeof va === "string" ? va.localeCompare(vb as string) : (va as number) - (vb as number)) * dir;
    });
  }, [rows, hits, active, sort]);

  const virt = useVirtualizer({ count: list.length, getScrollElement: () => listRef.current, estimateSize: () => 24, overscan: 20 });
  const open = (r: ScreenerRow) => {
    const kind = r.kind === "perp" ? "perp" : "spot";
    setMarket(kind, r.marketId);
    go(kind === "perp" ? "perps" : "spot");
  };

  return (
    <div className="flex h-full min-h-0 ltx-desk">
      <aside className="flex w-60 shrink-0 flex-col gap-1 overflow-y-auto bg-panel p-2 hairline-r">
        <button
          onClick={() => setActive(null)}
          className={`flex h-7 items-center rounded-control px-2 text-left text-data ${active == null ? "bg-hover text-primary" : "text-secondary hover:text-primary"}`}
        >
          {t("Alle Märkte")}
        </button>
        {filters.map((f) => (
          <div
            key={f.id}
            className={`group flex h-7 items-center gap-1 rounded-control px-2 text-data ${active === f.id ? "bg-hover text-primary" : "text-secondary hover:text-primary"}`}
          >
            <button className="flex-1 truncate text-left" onClick={() => setActive(f.id)}>
              {f.name}
            </button>
            <span className="tnum text-label text-muted">{hits.get(f.id)?.length ?? 0}</span>
            <button
              title={f.alarm ? t("Alarm aus") : t("Alarm an: Mitteilung, wenn ein Markt neu dazukommt")}
              className={f.alarm ? "text-accent" : "text-muted hover:text-primary"}
              onClick={async () => {
                const r = await act(t("Screener-Alarm"), () => ipc.screenerSetAlarm(f.id, !f.alarm));
                if (r) setFilters(r);
              }}
            >
              {f.alarm ? <Bell size={12} /> : <BellOff size={12} />}
            </button>
            {!f.builtin && (
              <>
                <button className="text-muted opacity-0 group-hover:opacity-100 hover:text-primary" onClick={() => setEdit(f)}>
                  …
                </button>
                <button
                  className="text-muted opacity-0 group-hover:opacity-100 hover:text-short"
                  onClick={async () => {
                    const r = await act(t("Filter löschen"), () => ipc.screenerDeleteFilter(f.id));
                    if (r) {
                      setFilters(r);
                      if (active === f.id) setActive(null);
                    }
                  }}
                >
                  <Trash2 size={12} />
                </button>
              </>
            )}
          </div>
        ))}
        <Button variant="outline" onClick={() => setEdit({ id: 0, name: "", conds: [{ col: "relVol", op: "gte", value: "2" }], alarm: false, builtin: false })}>
          <Plus size={12} /> {t("Eigener Filter")}
        </Button>
        {edit && (
          <FilterEditor
            key={edit.id}
            value={edit}
            onCancel={() => setEdit(null)}
            onSaved={(r) => {
              setFilters(r);
              setEdit(null);
            }}
          />
        )}
      </aside>
      <div className="flex min-h-0 flex-1 flex-col bg-panel">
        <div className="flex items-center gap-3 px-3 py-2 text-label text-muted hairline-b">
          <span className="text-data text-primary">Screener</span>
          <span className="tnum">{t("{count} Treffer", { count: list.length })}</span>
          <span className="ml-auto tnum">
            {t("Kerzen {candles}/{markets} · rel. Volumen und Hoch/Tief füllen sich nach und nach", { candles: info.candles, markets: info.markets })}
          </span>
        </div>
        <div className={`grid ${GRID} gap-2 px-3 py-1 text-label text-muted`}>
          {COLS.map((c) => (
            <button
              key={c.k}
              onClick={() => setSort((s) => ({ k: c.k, desc: s.k === c.k ? !s.desc : c.k !== "name" }))}
              className={`flex items-center gap-1 ${c.k === "name" ? "" : "justify-end"} ${sort.k === c.k ? "text-primary" : "hover:text-primary"}`}
            >
              {t(c.label)}
              {sort.k === c.k && (sort.desc ? <ArrowDown size={11} /> : <ArrowUp size={11} />)}
            </button>
          ))}
        </div>
        {rows.size === 0 && <div className="p-6 text-center text-data text-muted">{t("Sammle Daten…")}</div>}
        <div ref={listRef} className="min-h-0 flex-1 overflow-y-auto">
          <div style={{ height: virt.getTotalSize(), position: "relative" }}>
            {virt.getVirtualItems().map((vi) => {
              const r = list[vi.index]!;
              return (
                <div
                  key={r.marketId}
                  onClick={() => open(r)}
                  style={{ position: "absolute", top: 0, left: 0, right: 0, height: 24, transform: `translateY(${vi.start}px)` }}
                  className={`grid ${GRID} cursor-pointer items-center gap-2 px-3 text-data tnum hover:bg-hover`}
                >
                  {COLS.map((c) => (
                    <span key={c.k} className="flex justify-end truncate first:justify-start">
                      {cell(r, c)}
                    </span>
                  ))}
                </div>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
}

function FilterEditor({ value, onCancel, onSaved }: { value: ScreenerFilter; onCancel: () => void; onSaved: (f: ScreenerFilter[]) => void }) {
  const [f, setF] = useState(value);
  const setCond = (i: number, p: Partial<ScreenerCond>) => setF({ ...f, conds: f.conds.map((c, j) => (j === i ? { ...c, ...p } : c)) });
  return (
    <div className="flex flex-col gap-2 rounded-control bg-elevated p-2">
      <input
        className="h-6 rounded-control border border-hairline bg-panel px-2 text-label"
        placeholder="Name"
        value={f.name}
        onChange={(e) => setF({ ...f, name: e.target.value })}
      />
      {f.conds.map((c, i) => (
        <div key={i} className="flex flex-col gap-1">
          <div className="flex items-center gap-1">
            <select
              className="h-6 flex-1 rounded-control border border-hairline bg-panel px-1 text-label"
              value={c.col}
              onChange={(e) => setCond(i, { col: e.target.value as ScreenerCol })}
            >
              {COND_COLS.map((o) => (
                <option key={o.id} value={o.id}>
                  {t(o.label)}
                </option>
              ))}
            </select>
            <button className="text-muted hover:text-short" onClick={() => setF({ ...f, conds: f.conds.filter((_, j) => j !== i) })}>
              <Trash2 size={12} />
            </button>
          </div>
          <div className="flex items-center gap-1">
            <select
              className="h-6 rounded-control border border-hairline bg-panel px-1 text-label"
              value={c.op}
              onChange={(e) => setCond(i, { op: e.target.value as CmpOp })}
            >
              {OPS.map((o) => (
                <option key={o.id} value={o.id}>
                  {o.label}
                </option>
              ))}
            </select>
            <NumberInput className="flex-1" value={c.value} onChange={(v) => setCond(i, { value: v })} />
          </div>
        </div>
      ))}
      <button
        className="flex items-center gap-1 text-label text-muted hover:text-primary"
        onClick={() => setF({ ...f, conds: [...f.conds, { col: "chg1h", op: "gte", value: "2" }] })}
      >
        <Plus size={11} /> {t("UND-Bedingung")}
      </button>
      <div className="grid grid-cols-2 gap-1">
        <Button variant="outline" onClick={onCancel}>
          {t("Abbrechen")}
        </Button>
        <Button
          variant="primary"
          disabled={!f.name.trim() || f.conds.length === 0}
          onClick={async () => {
            const r = await act("Filter", () => ipc.screenerSaveFilter(f));
            if (r) onSaved(r);
          }}
        >
          {t("Speichern")}
        </Button>
      </div>
    </div>
  );
}
