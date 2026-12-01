import { memo, useEffect, useRef, useState } from "react";
import type { BookLevel } from "../../bindings";
import { decimalsOf, fixDp, fmtNum, groupDigits } from "../../lib/format";
import { useTrade } from "../../stores/trade";
import { useMarkets } from "../../stores/markets";
import { useConnection } from "../../stores/connection";
import { useAppearance } from "../../lib/themes";
import { t } from "../../lib/i18n";

const rowPx = () => (document.documentElement.dataset.density === "komfort" ? 24 : 20);
type Mode = "both" | "bids" | "asks";

const Row = memo(function Row({
  l,
  side,
  maxCum,
  maxSz,
  pxDp,
  szDp,
  onPick,
}: {
  l: BookLevel | undefined;
  side: "bid" | "ask";
  maxCum: number;
  maxSz: number;
  pxDp: number;
  szDp: number;
  onPick: (px: string) => void;
}) {
  if (!l) return <div style={{ height: "var(--book-row)" }} />;
  const w = maxCum > 0 ? Math.min(100, (Number(l.cum) / maxCum) * 100) : 0;
  const ws = maxSz > 0 ? Math.min(100, (Number(l.sz) / maxSz) * 100) : 0;
  return (
    <div
      onClick={() => onPick(l.px)}
      style={{ height: "var(--book-row)" }}
      className="group relative grid cursor-pointer grid-cols-3 items-center px-3 text-data tnum hover:bg-hover"
    >
      <div className={`absolute inset-y-0 right-0 ${side === "bid" ? "depth-long" : "depth-short"}`} style={{ width: `${w}%` }} />
      <div className={`absolute inset-y-[3px] right-0 rounded-l-sm ${side === "bid" ? "depth-size-long" : "depth-size-short"}`} style={{ width: `${ws}%` }} />
      <div className="absolute inset-y-0 left-0 w-0.5 bg-accent opacity-0 group-hover:opacity-100" />
      <span className={`relative ${side === "bid" ? "text-long" : "text-short"}`}>{groupDigits(fixDp(l.px, pxDp))}</span>
      <span
        className="relative text-right hover:text-accent"
        title={t("Größe übernehmen")}
        onClick={(e) => {
          e.stopPropagation();
          useTrade.getState().pickSize(l.cum);
        }}
      >
        {groupDigits(fixDp(l.sz, szDp))}
      </span>
      <span className="relative text-right text-secondary">{groupDigits(fixDp(l.cum, szDp))}</span>
    </div>
  );
});

export function OrderBookPanel({ marketId, bare }: { marketId: string; bare?: boolean }) {
  const book = useTrade((s) => (s.feedMarket === marketId ? s.book : null));
  const steps = useTrade((s) => s.steps);
  const step = useTrade((s) => s.step);
  const setStep = useTrade((s) => s.setStep);
  const pickPrice = useTrade((s) => s.pickPrice);
  const market = useMarkets((s) => s.byId[marketId]);
  const [mode, setMode] = useState<Mode>("both");
  const stale = useConnection((s) => s.stale || s.status !== "connected");
  const density = useAppearance((s) => s.density);
  const body = useRef<HTMLDivElement>(null);
  const [rows, setRows] = useState(10);

  useEffect(() => {
    if (!body.current) return;
    const ro = new ResizeObserver(([e]) => {
      const h = e?.contentRect.height ?? 0;
      const ROW = rowPx();
      const per = mode === "both" ? Math.floor((h - 32) / 2 / ROW) : Math.floor((h - 32) / ROW);
      setRows(Math.max(1, per));
    });
    ro.observe(body.current);
    return () => ro.disconnect();
  }, [mode, density]);

  const activeStep = step ?? steps[0] ?? "0";
  const pxDp = activeStep !== "0" ? decimalsOf(activeStep) : (market?.pxDecimals ?? 2);
  const szDp = market?.szDecimals ?? 2;
  const asks = book?.asks.slice(0, mode === "bids" ? 0 : rows) ?? [];
  const bids = book?.bids.slice(0, mode === "asks" ? 0 : rows) ?? [];
  const maxCum = Math.max(Number(asks[asks.length - 1]?.cum ?? 0), Number(bids[bids.length - 1]?.cum ?? 0));
  const maxSz = Math.max(0, ...asks.map((l) => Number(l.sz)), ...bids.map((l) => Number(l.sz)));
  const bidSum = Number(bids[bids.length - 1]?.cum ?? 0);
  const askSum = Number(asks[asks.length - 1]?.cum ?? 0);
  const bidShare = bidSum + askSum > 0 ? Math.round((bidSum / (bidSum + askSum)) * 100) : 50;
  const lastSide = useTrade((s) => (s.feedMarket === marketId ? s.trades[0]?.side : undefined));
  const markPx = useMarkets((s) => s.ctxs[marketId]?.markPx ?? null);

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex h-8 shrink-0 items-center gap-2 px-3 hairline-b">
        {!bare && <span className="text-data text-primary">{t("Orderbuch")}</span>}
        {stale && <span className="rounded-control bg-elevated px-1 text-label text-warning">{t("veraltet")}</span>}
        <div className="flex-1" />
        {(["both", "bids", "asks"] as Mode[]).map((m) => (
          <button
            key={m}
            aria-label={m === "both" ? t("Beide Seiten") : m === "bids" ? t("Nur Gebote") : t("Nur Angebote")}
            onClick={() => setMode(m)}
            className={`flex size-5 flex-col justify-center gap-px rounded-control p-0.5 ${mode === m ? "bg-hover" : ""}`}
          >
            <span className={`h-1 rounded-sm ${m === "bids" ? "bg-long" : "bg-short"} ${m === "both" || m === "asks" ? "" : "opacity-30"}`} />
            <span className={`h-1 rounded-sm ${m === "asks" ? "bg-short" : "bg-long"} ${m === "both" || m === "bids" ? "" : "opacity-30"}`} />
          </button>
        ))}
        <select
          aria-label={t("Gruppierung")}
          value={activeStep}
          onChange={(e) => setStep(e.target.value)}
          className="h-6 rounded-control bg-elevated px-1 text-label tnum text-secondary outline-none"
        >
          {steps.map((s) => (
            <option key={s} value={s}>
              {s}
            </option>
          ))}
        </select>
      </div>
      <div className="grid grid-cols-3 px-3 py-1 text-label text-muted">
        <span>{t("Preis")}</span>
        <span className="text-right">{t("Größe ({base})", { base: market?.base ?? "" })}</span>
        <span className="text-right">{t("Summe")}</span>
      </div>
      <div ref={body} className={`flex min-h-0 flex-1 flex-col overflow-hidden ${stale ? "opacity-50" : ""}`}>
        {mode !== "bids" && (
          <div className="flex flex-col-reverse">
            {Array.from({ length: rows }, (_, i) => (
              <Row key={i} l={asks[i]} side="ask" maxCum={maxCum} maxSz={maxSz} pxDp={pxDp} szDp={szDp} onPick={pickPrice} />
            ))}
          </div>
        )}
        <div className="flex h-8 shrink-0 items-center gap-2 border-y border-hairline bg-elevated px-3 tnum">
          <span className={`text-[15px] font-semibold ${lastSide === "buy" ? "text-long glow-long" : lastSide === "sell" ? "text-short glow-short" : "text-primary"}`}>
            {lastSide === "buy" ? "↑" : lastSide === "sell" ? "↓" : ""}
            {fmtNum(book?.mid ?? null, pxDp)}
          </span>
          <span className="text-label text-muted underline decoration-dotted underline-offset-2">{fmtNum(markPx)}</span>
          <span className="flex-1" />
          <span className="rounded-control bg-base px-1.5 py-px text-label text-secondary">
            {fmtNum(book?.spread ?? null)}
            {book?.spreadPct != null ? ` · ${book.spreadPct}%` : ""}
          </span>
        </div>
        {mode !== "asks" && (
          <div className="flex flex-col">
            {Array.from({ length: rows }, (_, i) => (
              <Row key={i} l={bids[i]} side="bid" maxCum={maxCum} maxSz={maxSz} pxDp={pxDp} szDp={szDp} onPick={pickPrice} />
            ))}
          </div>
        )}
        {!book && <div className="p-4 text-center text-data text-muted">{t("Warte auf Orderbuch…")}</div>}
      </div>
      {mode === "both" && book && (
        <div className="flex h-7 shrink-0 items-center gap-2 border-t border-hairline px-3 text-label tnum">
          <span className="text-long">B {bidShare}%</span>
          <div className="flex h-1.5 flex-1 overflow-hidden rounded-full bg-short/70">
            <div className="h-full rounded-full bg-long" style={{ width: `${bidShare}%` }} />
          </div>
          <span className="text-short">{100 - bidShare}% S</span>
        </div>
      )}
    </div>
  );
}
