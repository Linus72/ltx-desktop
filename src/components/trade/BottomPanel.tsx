import { useMemo, useState, type ReactNode } from "react";
import { ConnectPrompt } from "../ConnectPrompt";
import { Clock, History, Layers, ListChecks, Percent, Puzzle, Timer, Wallet } from "lucide-react";
import type { OpenOrder, Position } from "../../bindings";
import { Tabs } from "../Panel";
import { useAccount } from "../../stores/account";
import { t } from "../../lib/i18n";
import { enabledOf, usePlugins } from "../../stores/plugins";
import { PluginFrame } from "../plugins/PluginFrame";
import {
  BalancesTable,
  FillsTable,
  FundingTable,
  OpenOrdersTable,
  OrderHistoryTable,
  PositionsTable,
  TwapTable,
} from "./AccountTables";

type Tab = "positions" | "open" | "history" | "fills" | "funding" | "balances" | "twap" | `plugin:${string}`;

export function BottomPanel({
  kind,
  positionActions,
  onTpsl,
  orderActions,
  openOrdersHeader,
  marketId,
}: {
  kind: "perp" | "spot";
  marketId?: string;
  positionActions?: (p: Position) => ReactNode;
  onTpsl?: (p: Position) => void;
  orderActions?: (o: OpenOrder) => ReactNode;
  openOrdersHeader?: ReactNode;
}) {
  const full = useAccount((s) => s.snap);
  const [onlyThis, setOnlyThis] = useState(false);
  const snap =
    onlyThis && marketId
      ? {
          ...full,
          positions: full.positions.filter((p) => p.marketId === marketId),
          openOrders: full.openOrders.filter((o) => o.marketId === marketId),
          fills: full.fills.filter((f) => f.marketId === marketId),
          twaps: full.twaps.filter((t) => t.marketId === marketId),
        }
      : full;
  const perpOrders = snap.openOrders.filter((o) => !o.marketId.startsWith("spot:"));
  const spotOrders = snap.openOrders.filter((o) => o.marketId.startsWith("spot:"));
  const orders = kind === "perp" ? perpOrders : spotOrders;
  const pluginState = usePlugins((s) => s.state);
  const panels = useMemo(() => enabledOf(pluginState, "panel"), [pluginState]);
  const base = (
    kind === "perp"
      ? [
          { id: "positions", label: t("Positionen"), badge: snap.positions.length, icon: Layers },
          { id: "open", label: t("Offene Orders"), badge: orders.length, icon: ListChecks },
          { id: "history", label: t("Order-Historie"), icon: History },
          { id: "fills", label: "Trades", icon: Clock },
          { id: "twap", label: "TWAP", badge: snap.twaps.length, icon: Timer },
          { id: "funding", label: "Funding", icon: Percent },
          { id: "balances", label: t("Guthaben"), icon: Wallet },
        ]
      : [
          { id: "balances", label: t("Guthaben"), icon: Wallet },
          { id: "open", label: t("Offene Orders"), badge: orders.length, icon: ListChecks },
          { id: "history", label: t("Order-Historie"), icon: History },
          { id: "fills", label: "Trades", icon: Clock },
        ]
  ) as { id: Tab; label: string; badge?: number; icon?: typeof Layers }[];
  const tabs = [...base, ...panels.map((p) => ({ id: `plugin:${p.folder}` as Tab, label: p.manifest?.name ?? p.folder, icon: Puzzle }))];
  const [picked, setTab] = useState<Tab>(base[0]!.id);
  const tab = tabs.some((t) => t.id === picked) ? picked : base[0]!.id;
  const panel = tab.startsWith("plugin:") ? panels.find((p) => `plugin:${p.folder}` === tab) : undefined;

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex items-center">
        <Tabs tabs={tabs} value={tab} onChange={setTab} className="flex-1" />
        {tab === "open" && openOrdersHeader}
        {marketId && (
          <label className="flex h-8 items-center gap-1.5 px-3 text-label text-secondary hairline-b">
            <input type="checkbox" checked={onlyThis} onChange={(e) => setOnlyThis(e.target.checked)} className="size-3 accent-[var(--color-accent)]" />
            {t("Nur dieser Markt")}
          </label>
        )}
      </div>
      <div className="min-h-0 flex-1 overflow-auto">
        {panel ? (
          <PluginFrame key={panel.folder} info={panel} className="block size-full" />
        ) : !snap.active ? (
          <ConnectPrompt />
        ) : (
          <>
            {tab === "positions" && <PositionsTable actions={positionActions} onTpsl={onTpsl} rows={snap.positions} />}
            {tab === "open" && <OpenOrdersTable rows={orders} actions={orderActions} />}
            {tab === "history" && <OrderHistoryTable />}
            {tab === "fills" && (
              <FillsTable rows={snap.fills.filter((f) => (kind === "spot") === Boolean(f.marketId?.startsWith("spot:")))} />
            )}
            {tab === "funding" && <FundingTable />}
            {tab === "balances" && <BalancesTable />}
            {tab === "twap" && <TwapTable rows={snap.twaps} />}
          </>
        )}
      </div>
    </div>
  );
}
