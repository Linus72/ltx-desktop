import { useMemo, useRef, useState } from "react";
import { categoryLabel } from "../lib/categories";
import { CoinIcon } from "../components/CoinIcon";
import { useVirtualizer } from "@tanstack/react-virtual";
import { ArrowDown, ArrowUp, Search, Star } from "lucide-react";
import type { MarketCtx, MarketEntry } from "../bindings";
import { useMarkets } from "../stores/markets";
import { useNav } from "../stores/nav";
import { useTrade } from "../stores/trade";
import { fmtCompact, fmtNum, fmtPct, signClass } from "../lib/format";
import { MarketBadges } from "../components/trade/SymbolSelector";
import { t } from "../lib/i18n";

type SortKey = "name" | "price" | "change" | "volume" | "oi" | "funding";
type Filter = "all" | "fav" | "perp" | "spot" | "outcome" | "new" | "hip3" | `cat:${string}`;

const num = (s: string | null | undefined) => (s == null ? -Infinity : Number(s));
const val = (k: SortKey, m: MarketEntry, c: MarketCtx | undefined): number | string => {
  switch (k) {
    case "name":
      return m.display;
    case "price":
      return num(c?.markPx ?? c?.midPx);
    case "change":
      return num(c?.changePct);
    case "volume":
      return num(c?.dayNtlVlm);
    case "oi":
      return num(c?.oiUsd);
    case "funding":
      return num(c?.fundingPct);
  }
};

const COLS = "grid-cols-[28px_minmax(180px,1fr)_120px_90px_120px_120px_110px]";

function Mini({ title, rows, onPick }: { title: string; rows: { m: MarketEntry; c?: MarketCtx }[]; onPick: (m: MarketEntry) => void }) {
  return (
    <div className="flex min-w-0 flex-1 flex-col bg-panel">
      <div className="flex h-8 items-center px-3 text-data text-primary hairline-b">{title}</div>
      {rows.map(({ m, c }) => (
        <button key={m.id} onClick={() => onPick(m)} className="flex h-row items-center gap-2 px-3 text-data hover:bg-hover">
          <CoinIcon symbol={m.base} size={16} />
          <span className="flex-1 truncate text-left">{m.display}</span>
          <span className="tnum">{fmtNum(c?.markPx ?? c?.midPx)}</span>
          <span className={`w-16 text-right tnum ${signClass(c?.changePct)}`}>{fmtPct(c?.changePct)}</span>
        </button>
      ))}
      {rows.length === 0 && <div className="p-3 text-data text-muted">–</div>}
    </div>
  );
}

export function MarketsPage() {
  const markets = useMarkets((s) => s.markets);
  const ctxs = useMarkets((s) => s.ctxs);
  const categories = useMarkets((s) => s.categories);
  const toggleFavorite = useMarkets((s) => s.toggleFavorite);
  const go = useNav((s) => s.go);
  const setMarket = useTrade((s) => s.setMarket);
  const [q, setQ] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [sort, setSort] = useState<{ k: SortKey; desc: boolean }>({ k: "volume", desc: true });
  const listRef = useRef<HTMLDivElement>(null);

  const loaded = useMarkets((s) => s.loaded);
  const open = (m: MarketEntry) => {
    const kind = m.kind === "perp" ? "perp" : "spot";
    setMarket(kind, m.id);
    go(kind === "perp" ? "perps" : "spot");
  };

  const live = useMemo(() => markets.filter((m) => !m.delisted && m.kind !== "outcome"), [markets]);
  const movers = useMemo(() => {
    const withCtx = live.filter((m) => ctxs[m.id]?.changePct != null && Number(ctxs[m.id]?.dayNtlVlm ?? 0) >= 50_000);
    const sorted = [...withCtx].sort((a, b) => num(ctxs[b.id]?.changePct) - num(ctxs[a.id]?.changePct));
    return {
      gainers: sorted.slice(0, 6).map((m) => ({ m, c: ctxs[m.id] })),
      losers: sorted.slice(-6).reverse().map((m) => ({ m, c: ctxs[m.id] })),
      fresh: live.filter((m) => m.isNew).sort((a, b) => b.firstSeen - a.firstSeen).slice(0, 6).map((m) => ({ m, c: ctxs[m.id] })),
    };
  }, [live, ctxs]);

  const rows = useMemo(() => {
    const needle = q.trim().toLowerCase();
    const list = markets.filter((m) => {
      if (needle && !m.display.toLowerCase().includes(needle) && !m.coin.toLowerCase().includes(needle)) return false;
      if (!needle && m.delisted && filter !== "all") return false;
      if (filter === "fav") return m.favorite;
      if (filter === "perp") return m.kind === "perp";
      if (filter === "spot") return m.kind === "spot";
      if (filter === "outcome") return m.kind === "outcome";
      if (filter === "new") return m.isNew;
      if (filter === "hip3") return m.kind === "perp" && m.dex !== "";
      if (filter.startsWith("cat:")) return m.categories.includes(filter.slice(4));
      return true;
    });
    const dir = sort.desc ? -1 : 1;
    return list.sort((a, b) => {
      const va = val(sort.k, a, ctxs[a.id]);
      const vb = val(sort.k, b, ctxs[b.id]);
      return (typeof va === "string" ? va.localeCompare(vb as string) : va - (vb as number)) * dir;
    });
  }, [markets, ctxs, q, filter, sort]);

  const virt = useVirtualizer({ count: rows.length, getScrollElement: () => listRef.current, estimateSize: () => 24, overscan: 20 });
  const head = (k: SortKey, label: string, right = true) => (
    <button
      onClick={() => setSort((s) => ({ k, desc: s.k === k ? !s.desc : k !== "name" }))}
      className={`flex items-center gap-1 ${right ? "justify-end" : ""} ${sort.k === k ? "text-primary" : "hover:text-primary"}`}
    >
      {label}
      {sort.k === k && (sort.desc ? <ArrowDown size={12} /> : <ArrowUp size={12} />)}
    </button>
  );
  const filters: { id: Filter; label: string }[] = [
    { id: "all", label: t("Alle") },
    { id: "fav", label: t("Favoriten") },
    { id: "perp", label: "Perps" },
    { id: "spot", label: "Spot" },
    { id: "outcome", label: "Outcomes" },
    { id: "new", label: t("Neu") },
    { id: "hip3", label: "HIP-3" },
    ...categories.map((c) => ({ id: `cat:${c}` as Filter, label: categoryLabel(c) })),
  ];

  return (
    <div className="flex h-full min-h-0 flex-col gap-px bg-hairline">
      <div className="flex gap-px">
        <Mini title={t("Gewinner 24h")} rows={movers.gainers} onPick={open} />
        <Mini title={t("Verlierer 24h")} rows={movers.losers} onPick={open} />
        <Mini title={t("Neue Listings")} rows={movers.fresh} onPick={open} />
      </div>
      <div className="flex min-h-0 flex-1 flex-col bg-panel">
        <div className="flex items-center gap-3 px-3 py-2 hairline-b">
          <div className="flex h-input w-64 items-center gap-2 rounded-control border border-hairline bg-elevated px-2 focus-within:border-accent">
            <Search size={14} className="text-muted" />
            <input value={q} onChange={(e) => setQ(e.target.value)} placeholder={t("Suchen")} className="flex-1 bg-transparent text-input outline-none" />
          </div>
          <div className="flex gap-1 overflow-x-auto">
            {filters.map((f) => (
              <button
                key={f.id}
                onClick={() => setFilter(f.id)}
                className={`h-6 shrink-0 rounded-control px-2 text-label capitalize ${filter === f.id ? "bg-hover text-primary" : "text-secondary hover:text-primary"}`}
              >
                {f.label}
              </button>
            ))}
          </div>
          <span className="ml-auto text-label text-muted tnum">{t("{count} Märkte", { count: rows.length })}</span>
        </div>
        <div className={`grid ${COLS} gap-2 px-3 py-1 text-label text-muted`}>
          <span />
          {head("name", "Symbol", false)}
          {head("price", t("Preis"))}
          {head("change", "24h")}
          {head("volume", t("Volumen 24h"))}
          {head("oi", "Open Interest")}
          {head("funding", "Funding 1h")}
        </div>
        {!loaded && <div className="p-6 text-center text-data text-muted">{t("Lade Märkte…")}</div>}
        {loaded && rows.length === 0 && <div className="p-6 text-center text-data text-muted">{t("Keine Märkte für diesen Filter")}</div>}
        <div ref={listRef} className="min-h-0 flex-1 overflow-y-auto">
          <div style={{ height: virt.getTotalSize(), position: "relative" }}>
            {virt.getVirtualItems().map((vi) => {
              const m = rows[vi.index]!;
              const c = ctxs[m.id];
              return (
                <div
                  key={m.id}
                  onClick={() => open(m)}
                  style={{ position: "absolute", top: 0, left: 0, right: 0, height: 24, transform: `translateY(${vi.start}px)` }}
                  className={`grid ${COLS} items-center gap-2 px-3 text-data hover:bg-hover`}
                >
                  <button
                    aria-label={t("Favorit")}
                    onClick={(e) => {
                      e.stopPropagation();
                      toggleFavorite(m.id);
                    }}
                    className={m.favorite ? "text-accent" : "text-muted hover:text-secondary"}
                  >
                    <Star size={14} strokeWidth={1.75} fill={m.favorite ? "currentColor" : "none"} />
                  </button>
                  <span className="flex min-w-0 items-center gap-1.5">
                    <CoinIcon symbol={m.base} size={16} />
                    <span className="truncate">{m.display}</span>
                    <MarketBadges m={m} />
                  </span>
                  <span className="text-right tnum">{fmtNum(c?.markPx ?? c?.midPx)}</span>
                  <span className={`text-right tnum ${signClass(c?.changePct)}`}>{fmtPct(c?.changePct)}</span>
                  <span className="text-right tnum">{fmtCompact(c?.dayNtlVlm, "$")}</span>
                  <span className="text-right tnum">{m.kind === "perp" ? fmtCompact(c?.oiUsd, "$") : "–"}</span>
                  <span className={`text-right tnum ${signClass(c?.fundingPct)}`}>{m.kind === "perp" ? fmtPct(c?.fundingPct, 4) : "–"}</span>
                </div>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
}
