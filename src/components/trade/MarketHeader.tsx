import { useEffect, useRef, useState } from "react";
import { useMarkets } from "../../stores/markets";
import { useTrade } from "../../stores/trade";
import { arrow, fmtCompact, fmtNum, fmtPct, signClass } from "../../lib/format";
import { t } from "../../lib/i18n";
import { SymbolSelector } from "./SymbolSelector";
import { ProTools } from "./ProTools";

function Stat({ label, value, className = "" }: { label: string; value: React.ReactNode; className?: string }) {
  return (
    <div className="flex flex-col justify-center gap-0.5">
      <span className="text-label text-muted">{label}</span>
      <span className={`text-data tnum ${className}`}>{value}</span>
    </div>
  );
}

function useFundingCountdown() {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, []);
  const left = 3_600_000 - (now % 3_600_000);
  const m = Math.floor(left / 60_000);
  const s = Math.floor((left % 60_000) / 1000);
  return `00:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function MarketHeader({ kind }: { kind: "perp" | "spot" }) {
  const id = useTrade((s) => (kind === "perp" ? s.perpId : s.spotId));
  const setMarket = useTrade((s) => s.setMarket);
  const live = useTrade((s) => (s.feedMarket === id ? s.ctx : null));
  const last = useTrade((s) => (s.feedMarket === id ? s.trades[0] : undefined));
  const fallback = useMarkets((s) => s.ctxs[id]);
  const ctx = live ?? fallback;
  const countdown = useFundingCountdown();
  const lastRef = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    const el = lastRef.current;
    if (!el || !last) return;
    el.classList.remove("flash-up", "flash-down");
    void el.offsetWidth;
    el.classList.add(last.side === "buy" ? "flash-up" : "flash-down");
  }, [last?.tid, last]);

  return (
    <div className="flex h-12 shrink-0 items-center gap-6 bg-panel px-2">
      <SymbolSelector kind={kind} value={id} onSelect={(v) => setMarket(kind, v)} />
      <div className="flex flex-col justify-center">
        <span ref={lastRef} className={`rounded-control px-1 text-[18px] font-semibold leading-6 tnum ${last ? (last.side === "buy" ? "text-long" : "text-short") : ""}`}>
          {last ? (last.side === "buy" ? "▲ " : "▼ ") : ""}
          {fmtNum(last?.px ?? ctx?.markPx)}
        </span>
      </div>
      {kind === "perp" && <Stat label="Mark" value={fmtNum(ctx?.markPx)} />}
      {kind === "perp" && <Stat label="Oracle" value={fmtNum(ctx?.oraclePx)} />}
      <Stat label="24h" value={`${arrow(ctx?.changePct)}${fmtPct(ctx?.changePct)}`} className={signClass(ctx?.changePct)} />
      <Stat label={t("24h Volumen")} value={fmtCompact(ctx?.dayNtlVlm, "$")} />
      {kind === "perp" && <Stat label={t("Open Interest")} value={fmtCompact(ctx?.oiUsd, "$")} />}
      {kind === "perp" && (
        <Stat
          label="Funding / Countdown"
          value={
            <>
              <span className={signClass(ctx?.fundingPct)}>{fmtPct(ctx?.fundingPct, 4)}</span>
              <span className="text-secondary"> / {countdown}</span>
            </>
          }
        />
      )}
      <ProTools marketId={id} />
    </div>
  );
}
