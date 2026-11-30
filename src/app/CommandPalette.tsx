import { useEffect, useMemo, useRef, useState } from "react";
import { CoinIcon } from "../components/CoinIcon";
import { Search } from "lucide-react";
import { PAGES, useNav } from "../stores/nav";
import { useMarkets } from "../stores/markets";
import { useTrade } from "../stores/trade";
import { useAccount } from "../stores/account";
import { ipc } from "../lib/ipc";
import { act } from "../lib/actions";
import { registerAction } from "./hotkeys";
import { t } from "../lib/i18n";

interface Item {
  id: string;
  group: "Symbol" | "Seite" | "Aktion";
  label: string;
  hint?: string;
  coin?: string;
  run: () => void;
}

export function CommandPalette() {
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState("");
  const [cursor, setCursor] = useState(0);
  const markets = useMarkets((s) => s.markets);
  const go = useNav((s) => s.go);
  const setMarket = useTrade((s) => s.setMarket);
  const canTrade = useAccount((s) => Boolean(s.snap.active?.canTrade));
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => registerAction("palette", () => setOpen((o) => !o)), []);
  useEffect(() => {
    if (open) {
      setQ("");
      setCursor(0);
      setTimeout(() => input.current?.focus(), 0);
    }
  }, [open]);

  const items = useMemo<Item[]>(() => {
    const needle = q.trim().toLowerCase();
    const pages: Item[] = PAGES.map((p) => ({ id: `page:${p.id}`, group: "Seite", label: t(p.label), run: () => go(p.id) }));
    const actions: Item[] = [
      { id: "a:cancel", group: "Aktion", label: t("Alle Orders stornieren"), run: () => void act(t("Storno"), () => ipc.cancelAll(null)) },
      { id: "a:kill", group: "Aktion", label: t("Kill-Switch öffnen (Kopfzeile)"), run: () => go("perps") },
      { id: "a:refresh", group: "Aktion", label: t("Märkte neu laden"), run: () => void ipc.refreshUniverse().then(() => useMarkets.getState().reload()) },
      { id: "a:wallet", group: "Aktion", label: t("Wallet verbinden"), run: () => go("settings") },
    ].filter((a) => canTrade || !a.id.startsWith("a:cancel")) as Item[];
    const syms: Item[] = markets
      .filter((m) => !m.delisted)
      .filter((m) => !needle || m.display.toLowerCase().includes(needle) || m.coin.toLowerCase().includes(needle))
      .slice(0, 40)
      .map((m) => ({
        id: m.id,
        group: "Symbol",
        label: m.display,
        coin: m.base,
        hint: m.kind === "perp" ? (m.dex ? `Perp · ${m.dex}` : "Perp") : m.kind === "spot" ? "Spot" : "Outcome",
        run: () => {
          const kind = m.kind === "perp" ? "perp" : "spot";
          setMarket(kind, m.id);
          go(kind === "perp" ? "perps" : "spot");
        },
      }));
    const f = (x: Item) => !needle || x.label.toLowerCase().includes(needle);
    return [...syms, ...pages.filter(f), ...actions.filter(f)];
  }, [q, markets, go, setMarket, canTrade]);

  if (!open) return null;
  const choose = (it: Item | undefined) => {
    if (!it) return;
    setOpen(false);
    it.run();
  };
  return (
    <div className="fixed inset-0 z-[150] flex justify-center bg-base/60 pt-24" onMouseDown={(e) => e.target === e.currentTarget && setOpen(false)}>
      <div role="dialog" aria-label={t("Befehlspalette")} className="flex h-fit max-h-[480px] w-[560px] flex-col rounded-panel border border-strong bg-elevated">
        <div className="flex items-center gap-2 px-3 py-2 hairline-b">
          <Search size={16} strokeWidth={1.75} className="text-muted" />
          <input
            ref={input}
            value={q}
            onChange={(e) => {
              setQ(e.target.value);
              setCursor(0);
            }}
            onKeyDown={(e) => {
              if (e.key === "Escape") setOpen(false);
              else if (e.key === "ArrowDown") {
                e.preventDefault();
                setCursor((c) => Math.min(items.length - 1, c + 1));
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setCursor((c) => Math.max(0, c - 1));
              } else if (e.key === "Enter") choose(items[cursor]);
            }}
            placeholder={t("Symbol, Seite oder Aktion")}
            className="h-8 flex-1 bg-transparent text-input outline-none placeholder:text-muted"
          />
          <span className="text-label text-muted">esc</span>
        </div>
        <div className="min-h-0 overflow-y-auto py-1" role="listbox">
          {items.map((it, i) => (
            <button
              key={it.id}
              role="option"
              aria-selected={i === cursor}
              onMouseEnter={() => setCursor(i)}
              onClick={() => choose(it)}
              className={`flex h-row w-full items-center gap-3 px-3 text-data ${i === cursor ? "bg-hover text-primary" : "text-secondary"}`}
            >
              <span className="w-12 text-label text-muted">{t(`${it.group}||palette`)}</span>
              {it.coin && <CoinIcon symbol={it.coin} size={16} />}
              <span className="flex-1 text-left">{it.label}</span>
              {it.hint && <span className="text-label text-muted">{it.hint}</span>}
            </button>
          ))}
          {items.length === 0 && <div className="p-4 text-center text-data text-muted">{t("Nichts gefunden")}</div>}
        </div>
      </div>
    </div>
  );
}
