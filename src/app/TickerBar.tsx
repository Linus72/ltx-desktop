import { memo, useEffect, useRef, useState } from "react";
import { CoinIcon } from "../components/CoinIcon";
import { Flame, Star } from "lucide-react";
import { useMarkets } from "../stores/markets";
import { useTrade } from "../stores/trade";
import { useNav } from "../stores/nav";
import { useSettings } from "../stores/settings";
import { fmtNum, fmtPct, signClass } from "../lib/format";
import { t } from "../lib/i18n";

const Tick = memo(function Tick({ id }: { id: string }) {
  const m = useMarkets((s) => s.byId[id]);
  const c = useMarkets((s) => s.ctxs[id]);
  const px = c?.markPx ?? c?.midPx ?? null;
  const prev = useRef(px);
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    const el = ref.current;
    if (!el || px == null || prev.current == null || px === prev.current) {
      prev.current = px;
      return;
    }
    const up = Number(px) > Number(prev.current);
    prev.current = px;
    el.classList.remove("text-flash-up", "text-flash-down");
    void el.offsetWidth;
    el.classList.add(up ? "text-flash-up" : "text-flash-down");
  }, [px]);
  if (!m) return null;
  return (
    <button
      onClick={() => {
        const kind = m.kind === "perp" ? "perp" : "spot";
        useTrade.getState().setMarket(kind, m.id);
        useNav.getState().go(kind === "perp" ? "perps" : "spot");
      }}
      className="flex h-[22px] shrink-0 items-center gap-1.5 rounded-control px-1.5 text-label hover:bg-hover"
    >
      <CoinIcon symbol={m.base} size={14} />
      <span className="text-primary">{m.display}</span>
      <span ref={ref} className="tnum text-secondary">
        {fmtNum(px)}
      </span>
      <span className={`tnum ${signClass(c?.changePct)}`}>{fmtPct(c?.changePct)}</span>
    </button>
  );
});

export function TickerBar() {
  const show = useSettings((s) => s.s?.showTicker ?? true);
  const favs = useMarkets((s) => s.markets.filter((m) => m.favorite).map((m) => m.id).join(","));
  const loaded = useMarkets((s) => s.loaded);
  const [top, setTop] = useState("");
  useEffect(() => {
    if (favs || !loaded) return;
    const calc = () => {
      const { markets, ctxs } = useMarkets.getState();
      setTop(
        markets
          .filter((m) => m.kind === "perp" && !m.delisted && !m.dex)
          .sort((a, b) => Number(ctxs[b.id]?.dayNtlVlm ?? 0) - Number(ctxs[a.id]?.dayNtlVlm ?? 0))
          .slice(0, 10)
          .map((m) => m.id)
          .join(","),
      );
    };
    calc();
    const t = setInterval(calc, 10_000);
    return () => clearInterval(t);
  }, [favs, loaded]);
  if (!show) return null;
  const ids = (favs || top).split(",").filter(Boolean);
  return (
    <div
      className="flex h-[26px] shrink-0 items-center gap-0.5 overflow-x-auto bg-base px-2 hairline-b [scrollbar-width:none]"
      style={{ maskImage: "linear-gradient(90deg, #000 calc(100% - 64px), transparent)", WebkitMaskImage: "linear-gradient(90deg, #000 calc(100% - 64px), transparent)" }}
      data-tour="ticker"
    >
      <span className="mr-1 flex shrink-0 items-center gap-1 text-label text-muted">
        {favs ? (
          <Star size={11} strokeWidth={2} className="text-accent" fill="currentColor" />
        ) : (
          <Flame size={11} strokeWidth={2} className="text-warning" />
        )}
        {favs ? t("Favoriten") : t("Top-Volumen")}
      </span>
      {ids.map((id, i) => (
        <span key={id} className="flex h-full shrink-0 items-center">
          {i > 0 && <span className="mx-0.5 h-3 w-px bg-hairline" />}
          <Tick id={id} />
        </span>
      ))}
    </div>
  );
}
