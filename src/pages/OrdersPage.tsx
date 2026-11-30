import { useCallback, useEffect, useMemo, useState } from "react";
import { Download } from "lucide-react";
import type { Fill, FundingPayment, HistoricOrder, LedgerEntry } from "../bindings";
import { errorText, ipc } from "../lib/ipc";
import { fmtDateTime, fmtNum, signClass } from "../lib/format";
import { useAccount } from "../stores/account";
import { useMarkets } from "../stores/markets";
import { useNotices } from "../stores/notices";
import { Tabs } from "../components/Panel";
import { Button, Empty, Segmented } from "../components/ui";
import { FillsTable, FundingTable, OpenOrdersTable, Table, Td, Th } from "../components/trade/AccountTables";
import { orderActions } from "../components/trade/PositionActions";

type Tab = "open" | "history" | "fills" | "funding" | "twap" | "ledger";
const RANGES = [
  { id: "7", label: "7 Tage" },
  { id: "30", label: "30 Tage" },
  { id: "90", label: "90 Tage" },
  { id: "365", label: "1 Jahr" },
] as const;
type Range = (typeof RANGES)[number]["id"];

const DAY = 86_400_000;

export function OrdersPage() {
  const active = useAccount((s) => s.snap.active);
  const open = useAccount((s) => s.snap.openOrders);
  const byId = useMarkets((s) => s.byId);
  const [tab, setTab] = useState<Tab>("open");
  const [range, setRange] = useState<Range>("30");
  const [q, setQ] = useState("");
  const [side, setSide] = useState<"all" | "buy" | "sell">("all");
  const [data, setData] = useState<{ history?: HistoricOrder[]; fills?: Fill[]; funding?: FundingPayment[]; twap?: Fill[]; ledger?: LedgerEntry[] }>({});
  const [loading, setLoading] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const user = active?.user;
  useEffect(() => {
    if (!user || tab === "open") return;
    let c = false;
    const start = Date.now() - Number(range) * DAY;
    setLoading(true);
    setErr(null);
    const job: Promise<unknown> =
      tab === "history"
        ? ipc.orderHistory().then((history) => !c && setData((d) => ({ ...d, history })))
        : tab === "fills"
          ? ipc.fillsHistory(start).then((fills) => !c && setData((d) => ({ ...d, fills })))
          : tab === "funding"
            ? ipc.userFundingHistory(start).then((funding) => !c && setData((d) => ({ ...d, funding })))
            : tab === "twap"
              ? ipc.twapHistory().then((twap) => !c && setData((d) => ({ ...d, twap })))
              : ipc.ledgerHistory(start).then((ledger) => !c && setData((d) => ({ ...d, ledger })));
    job.catch((e) => !c && setErr(errorText(e))).finally(() => !c && setLoading(false));
    return () => {
      c = true;
    };
  }, [user, tab, range]);

  const name = useCallback((id: string | null | undefined, coin: string) => (id && byId[id]?.display) || coin, [byId]);
  const view = useMemo(() => {
    const match = (coin: string, id: string | null | undefined, isBuy?: boolean) =>
      (!q || name(id, coin).toLowerCase().includes(q.toLowerCase())) && (side === "all" || isBuy === undefined || isBuy === (side === "buy"));
    const since = Date.now() - Number(range) * DAY;
    return {
      open: open.filter((o) => match(o.coin, o.marketId, o.isBuy)),
      history: (data.history ?? []).filter((h) => h.statusTime >= since && match(h.order.coin, h.order.marketId, h.order.isBuy)),
      fills: (data.fills ?? []).filter((f) => match(f.coin, f.marketId, f.isBuy)),
      funding: (data.funding ?? []).filter((f) => match(f.coin, null)),
      twap: (data.twap ?? []).filter((f) => f.time >= since && match(f.coin, f.marketId, f.isBuy)),
      ledger: (data.ledger ?? []).filter((l) => !q || l.kind.toLowerCase().includes(q.toLowerCase())),
    };
  }, [open, data, q, side, range, name]);

  const exportCsv = async () => {
    const t = (ms: number) => new Date(ms).toISOString();
    const rows: string[][] =
      tab === "open"
        ? [["Zeit", "Symbol", "Typ", "Seite", "Preis", "Größe", "Gefüllt", "Trigger", "Reduce-only", "OID"],
           ...view.open.map((o) => [t(o.timestamp), name(o.marketId, o.coin), o.orderType, o.isBuy ? "Kauf" : "Verkauf", o.limitPx, o.origSz, o.filledSz, o.triggerPx ?? "", String(o.reduceOnly), String(o.oid)])]
        : tab === "history"
          ? [["Zeit", "Symbol", "Typ", "Seite", "Preis", "Größe", "Status", "OID"],
             ...view.history.map((h) => [t(h.statusTime), name(h.order.marketId, h.order.coin), h.order.orderType, h.order.isBuy ? "Kauf" : "Verkauf", h.order.limitPx, h.order.origSz, h.status, String(h.order.oid)])]
          : tab === "fills" || tab === "twap"
            ? [["Zeit", "Symbol", "Richtung", "Preis", "Größe", "Wert", "Gebühr", "Gebühren-Token", "PnL", "Hash"],
               ...(tab === "fills" ? view.fills : view.twap).map((f) => [t(f.time), name(f.marketId, f.coin), f.dir, f.px, f.sz, f.notional, f.fee, f.feeToken, f.closedPnl, f.hash])]
            : tab === "funding"
              ? [["Zeit", "Coin", "Positionsgröße", "Rate", "Zahlung USDC"], ...view.funding.map((f) => [t(f.time), f.coin, f.szi, f.rate, f.usdc])]
              : [["Zeit", "Art", "USDC", "Details", "Hash"], ...view.ledger.map((l) => [t(l.time), l.kind, l.usdc ?? "", l.detail, l.hash])];
    try {
      const path = await ipc.exportCsv(`ltx-${tab}-${new Date().toISOString().slice(0, 10)}.csv`, rows);
      if (path) useNotices.getState().push({ level: "success", title: "CSV-Export", body: path });
    } catch (e) {
      useNotices.getState().push({ level: "error", title: "CSV-Export", body: errorText(e) });
    }
  };

  if (!active) return <Empty>Kein Konto verbunden</Empty>;

  return (
    <div className="flex h-full min-h-0 flex-col bg-panel">
      <Tabs
        value={tab}
        onChange={setTab}
        tabs={[
          { id: "open", label: "Offene Orders", badge: open.length },
          { id: "history", label: "Order-Historie" },
          { id: "fills", label: "Trade-Historie" },
          { id: "funding", label: "Funding-Zahlungen" },
          { id: "twap", label: "TWAP-Historie" },
          { id: "ledger", label: "Ein- und Auszahlungen" },
        ]}
      />
      <div className="flex items-center gap-3 px-3 py-2 hairline-b">
        <input
          value={q}
          onChange={(e) => setQ(e.target.value)}
          placeholder={tab === "ledger" ? "Art filtern" : "Symbol filtern"}
          className="h-input w-48 rounded-control border border-hairline bg-elevated px-2 text-input outline-none focus:border-accent"
        />
        {tab !== "funding" && tab !== "ledger" && (
          <Segmented
            className="w-56"
            value={side}
            onChange={setSide}
            options={[
              { id: "all", label: "Alle" },
              { id: "buy", label: "Kauf" },
              { id: "sell", label: "Verkauf" },
            ]}
          />
        )}
        {tab !== "open" && <Segmented className="w-80" value={range} onChange={setRange} options={RANGES.map((r) => ({ id: r.id, label: r.label }))} />}
        {loading && <span className="text-label text-muted">Lade…</span>}
        <Button variant="outline" className="ml-auto" onClick={exportCsv}>
          <Download size={14} strokeWidth={1.75} /> CSV
        </Button>
      </div>
      <div className="min-h-0 flex-1 overflow-auto">
        {err && <Empty>{err}</Empty>}
        {!err && tab === "open" && <OpenOrdersTable rows={view.open} actions={active.canTrade ? orderActions : undefined} />}
        {!err && tab === "history" && (
          <Table
            empty={!loading && view.history.length === 0 && "Keine Orders im Zeitraum"}
            head={
              <>
                <Th>Zeit</Th>
                <Th>Symbol</Th>
                <Th>Typ</Th>
                <Th>Seite</Th>
                <Th right>Preis</Th>
                <Th right>Größe</Th>
                <Th>Status</Th>
              </>
            }
          >
            {view.history.slice(0, 2000).map((h) => (
              <tr key={`${h.order.oid}-${h.statusTime}`} className="hover:bg-hover">
                <Td className="text-secondary">{fmtDateTime(h.statusTime)}</Td>
                <Td>{name(h.order.marketId, h.order.coin)}</Td>
                <Td>{h.order.orderType}</Td>
                <Td className={h.order.isBuy ? "text-long" : "text-short"}>{h.order.isBuy ? "Kauf" : "Verkauf"}</Td>
                <Td right>{fmtNum(h.order.limitPx)}</Td>
                <Td right>{fmtNum(h.order.origSz)}</Td>
                <Td className="text-secondary">{h.status}</Td>
              </tr>
            ))}
          </Table>
        )}
        {!err && tab === "fills" && <FillsTable rows={view.fills} />}
        {!err && tab === "twap" && <FillsTable rows={view.twap} />}
        {!err && tab === "funding" && <FundingTable rows={view.funding} />}
        {!err && tab === "ledger" && (
          <Table
            empty={!loading && view.ledger.length === 0 && "Keine Ein- oder Auszahlungen im Zeitraum"}
            head={
              <>
                <Th>Zeit</Th>
                <Th>Art</Th>
                <Th right>USDC</Th>
                <Th>Details</Th>
              </>
            }
          >
            {view.ledger.map((l) => (
              <tr key={`${l.hash}-${l.time}`} className="hover:bg-hover">
                <Td className="text-secondary">{fmtDateTime(l.time)}</Td>
                <Td>{l.kind}</Td>
                <Td right className={signClass(l.usdc)}>
                  {fmtNum(l.usdc, 2)}
                </Td>
                <Td className="text-secondary">{l.detail}</Td>
              </tr>
            ))}
          </Table>
        )}
      </div>
    </div>
  );
}
