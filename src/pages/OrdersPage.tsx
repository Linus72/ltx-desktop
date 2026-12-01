import { useCallback, useEffect, useMemo, useState } from "react";
import { ConnectPrompt } from "../components/ConnectPrompt";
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
import { t } from "../lib/i18n";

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
    const iso = (ms: number) => new Date(ms).toISOString();
    const rows: string[][] =
      tab === "open"
        ? [[t("Zeit"), "Symbol", t("Typ"), t("Seite"), t("Preis"), t("Größe"), t("Gefüllt"), "Trigger", "Reduce-only", "OID"],
           ...view.open.map((o) => [iso(o.timestamp), name(o.marketId, o.coin), o.orderType, o.isBuy ? t("Kauf") : t("Verkauf"), o.limitPx, o.origSz, o.filledSz, o.triggerPx ?? "", String(o.reduceOnly), String(o.oid)])]
        : tab === "history"
          ? [[t("Zeit"), "Symbol", t("Typ"), t("Seite"), t("Preis"), t("Größe"), "Status", "OID"],
             ...view.history.map((h) => [iso(h.statusTime), name(h.order.marketId, h.order.coin), h.order.orderType, h.order.isBuy ? t("Kauf") : t("Verkauf"), h.order.limitPx, h.order.origSz, h.status, String(h.order.oid)])]
          : tab === "fills" || tab === "twap"
            ? [[t("Zeit"), "Symbol", t("Richtung"), t("Preis"), t("Größe"), t("Wert"), t("Gebühr"), t("Gebühren-Token"), "PnL", "Hash"],
               ...(tab === "fills" ? view.fills : view.twap).map((f) => [iso(f.time), name(f.marketId, f.coin), f.dir, f.px, f.sz, f.notional, f.fee, f.feeToken, f.closedPnl, f.hash])]
            : tab === "funding"
              ? [[t("Zeit"), "Coin", t("Positionsgröße"), "Rate", t("Zahlung USDC")], ...view.funding.map((f) => [iso(f.time), f.coin, f.szi, f.rate, f.usdc])]
              : [[t("Zeit"), t("Art"), "USDC", "Details", "Hash"], ...view.ledger.map((l) => [iso(l.time), l.kind, l.usdc ?? "", l.detail, l.hash])];
    try {
      const path = await ipc.exportCsv(`ltx-${tab}-${new Date().toISOString().slice(0, 10)}.csv`, rows);
      if (path) useNotices.getState().push({ level: "success", title: t("CSV-Export"), body: path });
    } catch (e) {
      useNotices.getState().push({ level: "error", title: t("CSV-Export"), body: errorText(e) });
    }
  };

  if (!active) return <ConnectPrompt />;

  return (
    <div className="flex h-full min-h-0 flex-col bg-panel">
      <Tabs
        value={tab}
        onChange={setTab}
        tabs={[
          { id: "open", label: t("Offene Orders"), badge: open.length },
          { id: "history", label: t("Order-Historie") },
          { id: "fills", label: t("Trade-Historie") },
          { id: "funding", label: t("Funding-Zahlungen") },
          { id: "twap", label: t("TWAP-Historie") },
          { id: "ledger", label: t("Ein- und Auszahlungen") },
        ]}
      />
      <div className="flex items-center gap-3 px-3 py-2 hairline-b">
        <input
          value={q}
          onChange={(e) => setQ(e.target.value)}
          placeholder={tab === "ledger" ? t("Art filtern") : t("Symbol filtern")}
          className="h-input w-48 rounded-control border border-hairline bg-elevated px-2 text-input outline-none focus:border-accent"
        />
        {tab !== "funding" && tab !== "ledger" && (
          <Segmented
            className="w-56"
            value={side}
            onChange={setSide}
            options={[
              { id: "all", label: t("Alle") },
              { id: "buy", label: t("Kauf") },
              { id: "sell", label: t("Verkauf") },
            ]}
          />
        )}
        {tab !== "open" && <Segmented className="w-80" value={range} onChange={setRange} options={RANGES.map((r) => ({ id: r.id, label: t(r.label) }))} />}
        {loading && <span className="text-label text-muted">{t("Lade…")}</span>}
        <Button variant="outline" className="ml-auto" onClick={exportCsv}>
          <Download size={14} strokeWidth={1.75} /> CSV
        </Button>
      </div>
      <div className="min-h-0 flex-1 overflow-auto">
        {err && <Empty>{err}</Empty>}
        {!err && tab === "open" && <OpenOrdersTable rows={view.open} actions={active.canTrade ? orderActions : undefined} />}
        {!err && tab === "history" && (
          <Table
            empty={!loading && view.history.length === 0 && t("Keine Orders im Zeitraum")}
            head={
              <>
                <Th>{t("Zeit")}</Th>
                <Th>Symbol</Th>
                <Th>{t("Typ")}</Th>
                <Th>{t("Seite")}</Th>
                <Th right>{t("Preis")}</Th>
                <Th right>{t("Größe")}</Th>
                <Th>Status</Th>
              </>
            }
          >
            {view.history.slice(0, 2000).map((h) => (
              <tr key={`${h.order.oid}-${h.statusTime}`} className="hover:bg-hover">
                <Td className="text-secondary">{fmtDateTime(h.statusTime)}</Td>
                <Td>{name(h.order.marketId, h.order.coin)}</Td>
                <Td>{h.order.orderType}</Td>
                <Td className={h.order.isBuy ? "text-long" : "text-short"}>{h.order.isBuy ? t("Kauf") : t("Verkauf")}</Td>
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
            empty={!loading && view.ledger.length === 0 && t("Keine Ein- oder Auszahlungen im Zeitraum")}
            head={
              <>
                <Th>{t("Zeit")}</Th>
                <Th>{t("Art")}</Th>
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
