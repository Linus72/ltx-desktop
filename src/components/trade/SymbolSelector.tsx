import { HoursFlag } from "../venue/HoursFlag";
import { useEffect, useMemo, useRef, useState } from "react";
import { categoryLabel } from "../../lib/categories";
import { t } from "../../lib/i18n";
import { CoinIcon } from "../CoinIcon";
import { useVirtualizer } from "@tanstack/react-virtual";
import { ChevronDown, Search, Star } from "lucide-react";
import type { MarketEntry } from "../../bindings";
import { useMarkets } from "../../stores/markets";
import { fmtCompact, fmtNum, fmtPct, signClass } from "../../lib/format";

type Filter = "fav" | "all" | "new" | "hip3" | `cat:${string}`;

export function MarketBadges({ m }: { m: MarketEntry }) {
  return (
    <>
      {m.isNew && <span className="rounded-control bg-accent px-1 text-[10px] font-semibold leading-4 text-accent-on">NEW</span>}
      {m.dex && <span className="rounded-control bg-elevated px-1 text-[10px] leading-4 text-secondary">{m.dex}</span>}
      {m.maxLeverage != null && <span className="rounded-control bg-elevated px-1 text-[10px] leading-4 text-secondary tnum">{m.maxLeverage}x</span>}
      {m.delisted && <span className="rounded-control bg-elevated px-1 text-[10px] leading-4 text-warning">{t("Delistet")}</span>}
      <HoursFlag id={m.id} />
    </>
  );
}

export function SymbolSelector({ kind, value, onSelect }: { kind: "perp" | "spot"; value: string; onSelect: (id: string) => void }) {
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const markets = useMarkets((s) => s.markets);
  const ctxs = useMarkets((s) => s.ctxs);
  const categories = useMarkets((s) => s.categories);
  const toggleFavorite = useMarkets((s) => s.toggleFavorite);
  const current = useMarkets((s) => s.byId[value]);
  const boxRef = useRef<HTMLDivElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const [cursor, setCursor] = useState(0);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (!boxRef.current?.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, [open]);

  const rows = useMemo(() => {
    const needle = q.trim().toLowerCase();
    const list = markets.filter((m) => {
      if (m.kind !== kind) return false;
      if (needle && !m.display.toLowerCase().includes(needle) && !m.coin.toLowerCase().includes(needle)) return false;
      if (filter === "fav") return m.favorite;
      if (filter === "new") return m.isNew;
      if (filter === "hip3") return m.dex !== "";
      if (filter.startsWith("cat:")) return m.categories.includes(filter.slice(4));
      return !m.delisted || needle !== "";
    });
    return list.sort((a, b) => Number(ctxs[b.id]?.dayNtlVlm ?? 0) - Number(ctxs[a.id]?.dayNtlVlm ?? 0));
  }, [markets, ctxs, q, filter, kind]);

  const virt = useVirtualizer({ count: rows.length, getScrollElement: () => listRef.current, estimateSize: () => 24, overscan: 12 });

  const choose = (id: string) => {
    onSelect(id);
    setOpen(false);
    setQ("");
  };

  const filters: { id: Filter; label: string }[] = [
    { id: "fav", label: t("Favoriten") },
    { id: "all", label: t("Alle") },
    { id: "new", label: t("Neu") },
    ...(kind === "perp" ? [{ id: "hip3" as Filter, label: "HIP-3" }] : []),
    ...(kind === "perp" ? categories.map((c) => ({ id: `cat:${c}` as Filter, label: t(categoryLabel(c)) })) : []),
  ];

  return (
    <div ref={boxRef} className="relative" data-tour="symbol">
      <button
        onClick={() => setOpen((o) => !o)}
        className="flex h-8 items-center gap-1.5 rounded-control px-2 text-nav font-semibold hover:bg-hover"
        aria-haspopup="listbox"
        aria-expanded={open}
      >
        {current && <CoinIcon symbol={current.base} size={20} />}
        {current?.display ?? t("Markt wählen")}
        {current && <MarketBadges m={current} />}
        <ChevronDown size={16} strokeWidth={1.75} className="text-secondary" />
      </button>
      {open && (
        <div className="absolute left-0 top-9 z-50 flex w-[560px] flex-col rounded-panel border border-strong bg-elevated">
          <div className="flex items-center gap-2 px-3 py-2 hairline-b">
            <Search size={16} strokeWidth={1.75} className="text-muted" />
            <input
              autoFocus
              value={q}
              onChange={(e) => {
                setQ(e.target.value);
                setCursor(0);
              }}
              onKeyDown={(e) => {
                if (e.key === "ArrowDown") {
                  e.preventDefault();
                  setCursor((c) => Math.min(rows.length - 1, c + 1));
                  virt.scrollToIndex(Math.min(rows.length - 1, cursor + 1));
                } else if (e.key === "ArrowUp") {
                  e.preventDefault();
                  setCursor((c) => Math.max(0, c - 1));
                  virt.scrollToIndex(Math.max(0, cursor - 1));
                } else if (e.key === "Enter" && rows[cursor]) choose(rows[cursor]!.id);
                else if (e.key === "Escape") setOpen(false);
              }}
              placeholder={t("Symbol suchen")}
              className="h-7 flex-1 bg-transparent text-input outline-none placeholder:text-muted"
            />
          </div>
          <div className="flex gap-1 overflow-x-auto px-3 py-1.5 hairline-b">
            {filters.map((f) => (
              <button
                key={f.id}
                onClick={() => setFilter(f.id)}
                className={`h-6 shrink-0 rounded-control px-2 text-label capitalize ${
                  filter === f.id ? "bg-hover text-primary" : "text-secondary hover:text-primary"
                }`}
              >
                {f.label}
              </button>
            ))}
          </div>
          <div className="grid grid-cols-[24px_1fr_110px_80px_90px] gap-2 px-3 py-1 text-label text-muted">
            <span />
            <span>Symbol</span>
            <span className="text-right">{t("Preis")}</span>
            <span className="text-right">24h</span>
            <span className="text-right">{t("Volumen")}</span>
          </div>
          <div ref={listRef} className="h-[380px] overflow-y-auto" role="listbox">
            <div style={{ height: virt.getTotalSize(), position: "relative" }}>
              {virt.getVirtualItems().map((vi) => {
                const m = rows[vi.index]!;
                const c = ctxs[m.id];
                return (
                  <div
                    key={m.id}
                    role="option"
                    aria-selected={m.id === value}
                    onClick={() => choose(m.id)}
                    style={{ position: "absolute", top: 0, left: 0, right: 0, height: 24, transform: `translateY(${vi.start}px)` }}
                    className={`grid grid-cols-[24px_1fr_110px_80px_90px] items-center gap-2 px-3 text-data hover:bg-hover ${
                      vi.index === cursor ? "bg-hover" : ""
                    }`}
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
                    <span className="flex min-w-0 items-center gap-1.5 truncate">
                      <CoinIcon symbol={m.base} size={16} />
                      <span className="truncate">{m.display}</span>
                      <MarketBadges m={m} />
                    </span>
                    <span className="text-right tnum">{fmtNum(c?.markPx ?? c?.midPx)}</span>
                    <span className={`text-right tnum ${signClass(c?.changePct)}`}>{fmtPct(c?.changePct)}</span>
                    <span className="text-right tnum text-secondary">{fmtCompact(c?.dayNtlVlm, "$")}</span>
                  </div>
                );
              })}
            </div>
            {rows.length === 0 && <div className="p-6 text-center text-data text-muted">{t("Keine Märkte gefunden")}</div>}
          </div>
        </div>
      )}
    </div>
  );
}
