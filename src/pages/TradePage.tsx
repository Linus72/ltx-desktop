import { useEffect, useState } from "react";
import { BookOpen, ListOrdered } from "lucide-react";
import { Splitter } from "../components/Splitter";
import { Panel } from "../components/Panel";
import { useLayout, type BookMode } from "../stores/layout";
import { useViewport } from "../lib/viewport";
import { useTrade } from "../stores/trade";
import { MarketHeader } from "../components/trade/MarketHeader";
import { ChartPanel } from "../components/trade/ChartPanel";
import { OrderBookPanel } from "../components/trade/OrderBookPanel";
import { TradesPanel } from "../components/trade/TradesPanel";
import { OrderPanel } from "../components/trade/OrderPanel";
import { BottomPanel } from "../components/trade/BottomPanel";
import { AccountOverview } from "../components/trade/AccountOverview";
import { MarketInfo } from "../components/trade/MarketInfo";
import { RiskGuardCard } from "../components/risk/RiskGuard";
import { useMarketFeed } from "../components/trade/useMarketFeed";
import { useChartView } from "../stores/chart";
import { useMarkets } from "../stores/markets";
import { ipc } from "../lib/ipc";
import { CancelAllButton, orderActions, usePositionActions } from "../components/trade/PositionActions";
import { t } from "../lib/i18n";

const MIN = { book: 220, panel: 260, bottom: 120 };

function BookColumn({ marketId, mode }: { marketId: string; mode: BookMode }) {
  const l = useLayout();
  const [tab, setTab] = useState<"book" | "trades">("book");
  const both = l.showBook && l.showTrades;
  if (!l.showBook && !l.showTrades) return null;
  if (!both) {
    return <Panel className="min-h-0 flex-1">{l.showBook ? <OrderBookPanel marketId={marketId} /> : <TradesPanel marketId={marketId} />}</Panel>;
  }
  if (mode === "tabs") {
    return (
      <Panel className="min-h-0 flex-1">
        <div className="flex h-8 shrink-0 items-stretch gap-3 px-3 hairline-b" role="tablist">
          {(
            [
              ["book", "Orderbuch", BookOpen],
              ["trades", "Trades", ListOrdered],
            ] as const
          ).map(([id, label, Icon]) => (
            <button
              key={id}
              role="tab"
              aria-selected={tab === id}
              onClick={() => setTab(id)}
              className={`relative flex items-center gap-1.5 text-data ${tab === id ? "text-primary" : "text-secondary hover:text-primary"}`}
            >
              <Icon size={13} strokeWidth={1.75} /> {t(label)}
              {tab === id && <span className="absolute inset-x-0 bottom-0 h-px bg-accent" />}
            </button>
          ))}
        </div>
        {tab === "book" ? <OrderBookPanel marketId={marketId} bare /> : <TradesPanel marketId={marketId} bare />}
      </Panel>
    );
  }
  if (mode === "split") {
    return (
      <div className="ltx-tstack flex min-h-0 flex-1 gap-1">
        <Panel className="min-h-0 flex-[5]">
          <OrderBookPanel marketId={marketId} />
        </Panel>
        <Panel className="min-h-0 flex-[4]">
          <TradesPanel marketId={marketId} />
        </Panel>
      </div>
    );
  }
  return (
    <>
      <Panel style={{ flex: `${l.bookSplit} 1 0` }}>
        <OrderBookPanel marketId={marketId} />
      </Panel>
      <Splitter
        axis="y"
        onDrag={(d) => {
          const col = document.getElementById("book-col")?.clientHeight ?? 600;
          l.set({ bookSplit: Math.min(0.85, Math.max(0.25, l.bookSplit + d / col)) });
        }}
      />
      <Panel style={{ flex: `${1 - l.bookSplit} 1 0` }}>
        <TradesPanel marketId={marketId} />
      </Panel>
    </>
  );
}

export function TradePage({ kind }: { kind: "perp" | "spot" }) {
  const layout = useLayout();
  const posActions = usePositionActions();
  const marketId = useTrade((s) => (kind === "perp" ? s.perpId : s.spotId));
  const load = useLayout((s) => s.load);
  useEffect(() => {
    void load();
  }, [load]);
  useMarketFeed(marketId);
  const chartMax = useChartView((s) => s.max);
  useEffect(() => () => useChartView.getState().setMax(false), []);
  useEffect(() => {
    void ipc.setActiveCoin(marketId || null);
  }, [marketId]);

  const loaded = useMarkets((s) => s.loaded);
  const exists = useMarkets((s) => Boolean(s.byId[marketId]));
  useEffect(() => {
    if (!loaded || exists) return;
    const { markets, ctxs } = useMarkets.getState();
    const best = markets
      .filter((m) => m.kind === kind && !m.delisted)
      .sort((a, b) => Number(ctxs[b.id]?.dayNtlVlm ?? 0) - Number(ctxs[a.id]?.dayNtlVlm ?? 0))[0];
    if (best) useTrade.getState().setMarket(kind, best.id);
  }, [loaded, exists, kind]);

  const left = layout.panelSide === "left";
  const hasBook = layout.showBook || layout.showTrades;
  const vp = useViewport();
  const auto = layout.preset !== "eigen";
  const fw = auto ? Math.min(1.35, Math.max(1, vp.w / 1440)) : 1;
  const fh = auto ? Math.min(1.4, Math.max(1, vp.h / 900)) : 1;
  const wide = auto && layout.bookMode === "stack" && layout.showBook && layout.showTrades && vp.w >= 1760;
  const bookMode: BookMode = wide ? "split" : layout.bookMode;
  const panelW = Math.round(Math.min(Math.max(layout.panelW, 360), layout.panelW * fw));
  const bookW = Math.round(wide ? Math.max(layout.bookW * fw, vp.w * 0.28) : layout.bookW * fw);
  const bottomH = Math.round(layout.bottomH * fh);
  const freeze = () => ({ panelW, bookW, bottomH, bookMode });
  const dragPanel = (d: number) => layout.set({ ...freeze(), panelW: Math.max(MIN.panel, panelW + (left ? d : -d)) });

  const orderColumn = (
    <div
      className="ltx-tstack flex min-h-0 shrink-0 flex-col gap-1 overflow-y-auto overflow-x-hidden"
      style={{ width: panelW }}
      data-tour="order-panel"
    >
      <Panel className="shrink-0">
        <OrderPanel kind={kind} marketId={marketId} />
      </Panel>
      {kind === "perp" && (
        <Panel className="shrink-0">
          <RiskGuardCard />
        </Panel>
      )}
      {layout.showAccount && (
        <Panel className="shrink-0" data-tour="account-overview">
          <AccountOverview kind={kind} />
        </Panel>
      )}
      <Panel className="shrink-0 grow">
        <MarketInfo kind={kind} marketId={marketId} />
      </Panel>
    </div>
  );

  return (
    <div className="ltx-trade flex h-full min-h-0 flex-col gap-1 bg-base p-1">
      <MarketHeader kind={kind} />
      <div className="flex min-h-0 flex-1">
        {left && !chartMax && (
          <>
            {orderColumn}
            <Splitter axis="x" onDrag={dragPanel} />
          </>
        )}
        <div className="flex min-w-0 flex-1 flex-col">
          <div className="flex min-h-0 flex-1">
            <Panel className="min-w-0 flex-1" data-tour="chart">
              <ChartPanel marketId={marketId} />
            </Panel>
            {hasBook && !chartMax && (
              <>
                <Splitter axis="x" onDrag={(d) => layout.set({ ...freeze(), bookW: Math.max(MIN.book, bookW - d) })} />
                <div id="book-col" className="flex min-h-0 flex-col" style={{ width: bookW }} data-tour="book">
                  <BookColumn marketId={marketId} mode={bookMode} />
                </div>
              </>
            )}
          </div>
          {layout.showBottom && !chartMax && (
            <>
              <Splitter axis="y" onDrag={(d) => layout.set({ ...freeze(), bottomH: Math.max(MIN.bottom, bottomH - d) })} />
              <Panel className="shrink-0" style={{ height: bottomH }} data-tour="positions">
                <BottomPanel
                  kind={kind}
                  marketId={marketId}
                  positionActions={posActions.render}
                  onTpsl={posActions.openTpsl}
                  orderActions={orderActions}
                  openOrdersHeader={<CancelAllButton marketId={marketId} />}
                />
                {posActions.dialog}
              </Panel>
            </>
          )}
        </div>
        {!left && !chartMax && (
          <>
            <Splitter axis="x" onDrag={dragPanel} />
            {orderColumn}
          </>
        )}
      </div>
    </div>
  );
}
