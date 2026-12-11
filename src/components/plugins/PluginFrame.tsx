import { useEffect, useRef } from "react";
import type { PluginInfo } from "../../bindings";
import { PluginBridge, type BridgeHandlers } from "../../lib/pluginHost";
import { T } from "../../lib/theme";
import { useMarkets } from "../../stores/markets";
import { useTrade } from "../../stores/trade";

const BOOK_LEVELS = 20;
const BOOK_MS = 250;
const TICKER_MS = 500;
const MARKETS_MS = 2000;

function throttle(fn: () => void, ms: number) {
  let last = 0;
  let timer: number | undefined;
  const run = () => {
    const now = Date.now();
    if (now - last >= ms) {
      last = now;
      fn();
    } else if (timer === undefined) {
      timer = window.setTimeout(() => {
        timer = undefined;
        last = Date.now();
        fn();
      }, ms - (now - last));
    }
  };
  return { run, cancel: () => window.clearTimeout(timer) };
}

export function activeMarket() {
  const id = useTrade.getState().feedMarket;
  const m = id ? useMarkets.getState().byId[id] : undefined;
  return m ? { id: m.id, coin: m.coin, display: m.display, kind: m.kind, pxDecimals: m.pxDecimals, szDecimals: m.szDecimals } : null;
}

function theme() {
  const { base, panel, elevated, hairline, primary, secondary, muted, accent, long, short, warning, info } = T;
  return { base, panel, elevated, hairline, primary, secondary, muted, accent, long, short, warning, info };
}

function ticker() {
  const s = useTrade.getState();
  return { market: activeMarket(), ctx: s.ctx };
}

function book() {
  const b = useTrade.getState().book;
  if (!b) return null;
  const lv = (l: { px: string; sz: string }) => ({ px: l.px, sz: l.sz });
  return {
    marketId: useTrade.getState().feedMarket,
    bids: b.bids.slice(0, BOOK_LEVELS).map(lv),
    asks: b.asks.slice(0, BOOK_LEVELS).map(lv),
    mid: b.mid,
    spread: b.spread,
    step: b.step,
    time: b.time,
  };
}

function markets() {
  const { markets: list, ctxs } = useMarkets.getState();
  return list.filter((m) => !m.delisted).map((m) => ({ id: m.id, coin: m.coin, display: m.display, kind: m.kind, ctx: ctxs[m.id] ?? null }));
}

export function PluginFrame({
  info,
  handlers,
  className = "",
  hidden = false,
  onBridge,
}: {
  info: PluginInfo;
  handlers?: BridgeHandlers;
  className?: string;
  hidden?: boolean;
  onBridge?: (b: PluginBridge | null) => void;
}) {
  const ref = useRef<HTMLIFrameElement>(null);
  const hRef = useRef(handlers);
  hRef.current = handlers;
  const onBridgeRef = useRef(onBridge);
  onBridgeRef.current = onBridge;
  const infoRef = useRef(info);
  infoRef.current = info;
  const key = `${info.url}|${info.approved.join(",")}`;

  useEffect(() => {
    const el = ref.current;
    const info = infoRef.current;
    if (!el || !info.url) return;
    const b = new PluginBridge(el, info, () => ({ market: activeMarket(), theme: theme() }), {
      lines: (l) => hRef.current?.lines?.(l),
      markers: (m) => hRef.current?.markers?.(m),
      ready: () => hRef.current?.ready?.(),
    });
    onBridgeRef.current?.(b);

    const subs: (() => void)[] = [];
    if (b.has("ticker")) {
      const t = throttle(() => b.send("ticker", ticker()), TICKER_MS);
      t.run();
      subs.push(t.cancel, useTrade.subscribe((s, p) => (s.ctx !== p.ctx || s.feedMarket !== p.feedMarket) && t.run()));
    }
    if (b.has("book")) {
      const t = throttle(() => {
        const v = book();
        if (v) b.send("book", v);
      }, BOOK_MS);
      t.run();
      subs.push(t.cancel, useTrade.subscribe((s, p) => s.book !== p.book && t.run()));
    }
    if (b.has("markets")) {
      let seen: unknown = null;
      const tick = () => {
        const cur = useMarkets.getState().ctxs;
        if (cur === seen) return;
        seen = cur;
        b.send("markets", markets());
      };
      tick();
      const id = window.setInterval(tick, MARKETS_MS);
      subs.push(() => window.clearInterval(id));
    }
    return () => {
      subs.forEach((f) => f());
      b.dispose();
      onBridgeRef.current?.(null);
    };
  }, [key]);

  if (!info.url) return null;
  return (
    <iframe
      ref={ref}
      src={info.url}
      sandbox="allow-scripts"
      referrerPolicy="no-referrer"
      title={info.manifest?.name ?? info.folder}
      className={hidden ? "pointer-events-none absolute size-0 border-0 opacity-0" : `border-0 ${className}`}
      aria-hidden={hidden || undefined}
      tabIndex={hidden ? -1 : undefined}
    />
  );
}
