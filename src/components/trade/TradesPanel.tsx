import { memo, useMemo } from "react";
import type { TapeTrade } from "../../bindings";
import { fmtNum, fmtTime } from "../../lib/format";
import { useTrade } from "../../stores/trade";
import { T } from "../../lib/theme";
import { locale, t } from "../../lib/i18n";

const TradeRow = memo(function TradeRow({ t }: { t: TapeTrade }) {
  return (
    <div className="grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)_4rem] items-center gap-x-2 px-3 text-data tnum" style={{ height: "var(--book-row)" }}>
      <span className={t.side === "buy" ? "text-long" : "text-short"}>{fmtNum(t.px)}</span>
      <span className="text-right">{fmtNum(t.sz)}</span>
      <span className="text-right text-muted">{fmtTime(t.time)}</span>
    </div>
  );
});

function Cvd({ trades }: { trades: TapeTrade[] }) {
  const path = useMemo(() => {
    const pts = trades.slice(0, 150).reverse().map((t) => Number(t.cvd));
    if (pts.length < 2) return "";
    const min = Math.min(...pts);
    const max = Math.max(...pts);
    const span = max - min || 1;
    return pts.map((v, i) => `${(i / (pts.length - 1)) * 100},${20 - ((v - min) / span) * 20}`).join(" ");
  }, [trades]);
  const last = trades[0]?.cvd;
  return (
    <div className="flex items-center gap-2 px-3 py-1 hairline-b">
      <span className="text-label text-muted">CVD</span>
      <svg viewBox="0 0 100 20" preserveAspectRatio="none" className="h-5 flex-1">
        {path && <polyline points={path} fill="none" stroke={last?.startsWith("-") ? T.short : T.long} strokeWidth={1} vectorEffect="non-scaling-stroke" />}
      </svg>
      <span className={`text-label tnum ${last?.startsWith("-") ? "text-short" : "text-long"}`}>{fmtNum(last ?? null)}</span>
    </div>
  );
}

const NONE: TapeTrade[] = [];

export function TradesPanel({ marketId, bare }: { marketId: string; bare?: boolean }) {
  const trades = useTrade((s) => (s.feedMarket === marketId ? s.trades : NONE));
  const tapeMin = useTrade((s) => s.tapeMin);
  const setTapeMin = useTrade((s) => s.setTapeMin);
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex h-8 shrink-0 items-center gap-2 px-3 text-data hairline-b">
        <span className="flex-1">{bare ? "" : "Trades"}</span>
        <label className="flex items-center gap-1 text-label text-muted">
          min $
          <select
            aria-label={t("Mindestgröße")}
            value={tapeMin}
            onChange={(e) => setTapeMin(e.target.value)}
            className="h-6 rounded-control bg-elevated px-1 text-label tnum text-secondary outline-none"
          >
            {["0", "100", "1000", "10000", "50000", "100000"].map((v) => (
              <option key={v} value={v}>
                {Number(v).toLocaleString(locale())}
              </option>
            ))}
          </select>
        </label>
      </div>
      <Cvd trades={trades} />
      <div className="grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)_4rem] gap-x-2 px-3 py-1 text-label text-muted">
        <span>{t("Preis")}</span>
        <span className="text-right">{t("Größe")}</span>
        <span className="text-right">{t("Zeit")}</span>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto overflow-x-hidden">
        {trades.slice(0, 80).map((t) => (
          <TradeRow key={`${t.tid}-${t.time}`} t={t} />
        ))}
        {trades.length === 0 && <div className="p-4 text-center text-data text-muted">{t("Noch keine Trades")}</div>}
      </div>
    </div>
  );
}
