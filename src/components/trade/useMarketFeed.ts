import { useEffect, useRef } from "react";
import { ipc } from "../../lib/ipc";
import { useTrade } from "../../stores/trade";
import { useMarkets } from "../../stores/markets";
import { useConnection } from "../../stores/connection";

export function useMarketFeed(marketId: string) {
  const interval = useTrade((s) => s.interval);
  const step = useTrade((s) => s.step);
  const tapeMin = useTrade((s) => s.tapeMin);
  const known = useMarkets((s) => Boolean(s.byId[marketId]));
  const network = useConnection((s) => s.network);
  const subRef = useRef<number | null>(null);

  useEffect(() => {
    if (!marketId || !known) return;
    let cancelled = false;
    const st = useTrade.getState();
    st.resetFeed(marketId);
    void ipc.bookSteps(marketId).then((steps) => !cancelled && st.setSteps(steps)).catch(() => {});
    void ipc
      .subscribeMarket(
        marketId,
        { interval: st.interval, step: st.step ?? undefined, minUsd: st.tapeMin || "0" },
        (b) => useTrade.getState().applyBatch(marketId, b),
      )
      .then((id) => {
        if (cancelled) void ipc.unsubscribeMarket(id);
        else subRef.current = id;
      });
    return () => {
      cancelled = true;
      if (subRef.current != null) void ipc.unsubscribeMarket(subRef.current);
      subRef.current = null;
    };
  }, [marketId, known, network]);

  useEffect(() => {
    if (subRef.current != null) void ipc.updateMarket(subRef.current, { interval, step: step ?? "0", minUsd: tapeMin || "0" });
  }, [interval, step, tapeMin]);
}
