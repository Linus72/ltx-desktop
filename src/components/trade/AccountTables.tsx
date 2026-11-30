import { useEffect, useState } from "react";
import { CoinIcon } from "../CoinIcon";
import type { Fill, FundingPayment, HistoricOrder, OpenOrder, Position, SpotBalance, TwapView } from "../../bindings";
import { errorText, ipc } from "../../lib/ipc";
import { fmtDateTime, fmtNum, fmtPct, signClass } from "../../lib/format";
import { useAccount } from "../../stores/account";
import { useMarkets } from "../../stores/markets";
import { Empty } from "../ui";
import { act } from "../../lib/actions";

export function Th({ children, right }: { children?: React.ReactNode; right?: boolean }) {
  return <th className={`h-row px-3 font-normal ${right ? "text-right" : "text-left"}`}>{children}</th>;
}
export function Td({ children, right, className = "" }: { children?: React.ReactNode; right?: boolean; className?: string }) {
  return <td className={`h-row whitespace-nowrap px-3 tnum ${right ? "text-right" : ""} ${className}`}>{children}</td>;
}

export function Table({ head, children, empty }: { head: React.ReactNode; children: React.ReactNode; empty?: string | false }) {
  return (
    <>
      <table className="w-full text-data">
        <thead className="sticky top-0 z-10 bg-panel text-label text-muted">
          <tr>{head}</tr>
        </thead>
        <tbody>{children}</tbody>
      </table>
      {empty && <Empty>{empty}</Empty>}
    </>
  );
}

function useDisplay() {
  const byId = useMarkets((s) => s.byId);
  return (marketId: string | null | undefined, coin: string) => {
    const m = marketId ? byId[marketId] : undefined;
    return (
      <span className="inline-flex items-center gap-1.5 align-middle">
        <CoinIcon symbol={m?.base ?? coin} size={14} />
        {m?.display ?? coin}
      </span>
    );
  };
}

export function PositionsTable({ actions, rows: given }: { actions?: (p: Position) => React.ReactNode; rows?: Position[] }) {
  const live = useAccount((s) => s.snap.positions);
  const rows = given ?? live;
  const ctxs = useMarkets((s) => s.ctxs);
  const name = useDisplay();
  return (
    <Table
      empty={rows.length === 0 && "Keine offenen Positionen"}
      head={
        <>
          <Th>Symbol</Th>
          <Th right>Größe</Th>
          <Th right>Wert</Th>
          <Th right>Einstieg</Th>
          <Th right>Mark</Th>
          <Th right>Liq.-Preis</Th>
          <Th right>Margin</Th>
          <Th right>PnL (ROE)</Th>
          <Th right>Funding</Th>
          <Th right>TP / SL</Th>
          {actions && <Th />}
        </>
      }
    >
      {rows.map((p) => (
        <tr key={p.marketId} className="hover:bg-hover">
          <Td>
            <span className={p.isLong ? "text-long" : "text-short"}>{name(p.marketId, p.coin)}</span>{" "}
            <span className="text-muted">
              {p.leverage}x {p.isCross ? "Cross" : "Isoliert"}
            </span>
          </Td>
          <Td right className={p.isLong ? "text-long" : "text-short"}>
            {fmtNum(p.szi)}
          </Td>
          <Td right>{fmtNum(p.positionValue, 2)}</Td>
          <Td right>{fmtNum(p.entryPx)}</Td>
          <Td right>{fmtNum(ctxs[p.marketId]?.markPx ?? p.markPx)}</Td>
          <Td right className="text-warning">
            {fmtNum(p.liqPx)}
          </Td>
          <Td right>{fmtNum(p.marginUsed, 2)}</Td>
          <Td right className={signClass(p.unrealizedPnl)}>
            {fmtNum(p.unrealizedPnl, 2)} ({fmtPct(p.roePct)})
          </Td>
          <Td right className={signClass(p.fundingSinceOpen)}>
            {fmtNum(p.fundingSinceOpen, 2)}
          </Td>
          <Td right>
            {fmtNum(p.tp)} / {fmtNum(p.sl)}
          </Td>
          {actions && <Td right>{actions(p)}</Td>}
        </tr>
      ))}
    </Table>
  );
}

export function OpenOrdersTable({ rows: given, actions }: { rows?: OpenOrder[]; actions?: (o: OpenOrder) => React.ReactNode }) {
  const live = useAccount((s) => s.snap.openOrders);
  const rows = given ?? live;
  const name = useDisplay();
  return (
    <Table
      empty={rows.length === 0 && "Keine offenen Orders"}
      head={
        <>
          <Th>Zeit</Th>
          <Th>Symbol</Th>
          <Th>Typ</Th>
          <Th>Seite</Th>
          <Th right>Preis</Th>
          <Th right>Größe</Th>
          <Th right>Gefüllt</Th>
          <Th right>Trigger</Th>
          <Th>Optionen</Th>
          {actions && <Th />}
        </>
      }
    >
      {rows.map((o) => (
        <tr key={o.oid} className="hover:bg-hover">
          <Td className="text-secondary">{fmtDateTime(o.timestamp)}</Td>
          <Td>{name(o.marketId, o.coin)}</Td>
          <Td>{o.orderType}</Td>
          <Td className={o.isBuy ? "text-long" : "text-short"}>{o.isBuy ? "Kauf" : "Verkauf"}</Td>
          <Td right>{fmtNum(o.limitPx)}</Td>
          <Td right>{fmtNum(o.origSz)}</Td>
          <Td right>{fmtNum(o.filledSz)}</Td>
          <Td right>{o.isTrigger ? o.triggerCondition || fmtNum(o.triggerPx) : "–"}</Td>
          <Td className="text-secondary">
            {[o.reduceOnly && "Reduce-only", o.tif, o.isPositionTpsl && "Pos-TP/SL"].filter(Boolean).join(" · ")}
          </Td>
          {actions && <Td right>{actions(o)}</Td>}
        </tr>
      ))}
    </Table>
  );
}

export function FillsTable({ rows: given }: { rows?: Fill[] }) {
  const live = useAccount((s) => s.snap.fills);
  const rows = given ?? live;
  const name = useDisplay();
  return (
    <Table
      empty={rows.length === 0 && "Noch keine Trades"}
      head={
        <>
          <Th>Zeit</Th>
          <Th>Symbol</Th>
          <Th>Richtung</Th>
          <Th right>Preis</Th>
          <Th right>Größe</Th>
          <Th right>Wert</Th>
          <Th right>Gebühr</Th>
          <Th right>PnL</Th>
        </>
      }
    >
      {rows.map((f) => (
        <tr key={`${f.tid}-${f.time}`} className="hover:bg-hover">
          <Td className="text-secondary">{fmtDateTime(f.time)}</Td>
          <Td>{name(f.marketId, f.coin)}</Td>
          <Td className={f.isBuy ? "text-long" : "text-short"}>{f.dir}</Td>
          <Td right>{fmtNum(f.px)}</Td>
          <Td right>{fmtNum(f.sz)}</Td>
          <Td right>{fmtNum(f.notional, 2)}</Td>
          <Td right className="text-secondary">
            {fmtNum(f.fee)} {f.feeToken}
          </Td>
          <Td right className={signClass(f.closedPnl)}>
            {fmtNum(f.closedPnl, 2)}
          </Td>
        </tr>
      ))}
    </Table>
  );
}

export function FundingTable({ rows: given }: { rows?: FundingPayment[] }) {
  const live = useAccount((s) => s.snap.fundings);
  const rows = given ?? live;
  return (
    <Table
      empty={rows.length === 0 && "Keine Funding-Zahlungen"}
      head={
        <>
          <Th>Zeit</Th>
          <Th>Coin</Th>
          <Th right>Positionsgröße</Th>
          <Th right>Rate</Th>
          <Th right>Zahlung (USDC)</Th>
        </>
      }
    >
      {rows.map((f) => (
        <tr key={`${f.coin}-${f.time}`} className="hover:bg-hover">
          <Td className="text-secondary">{fmtDateTime(f.time)}</Td>
          <Td>
            <span className="inline-flex items-center gap-1.5">
              <CoinIcon symbol={f.coin} size={14} />
              {f.coin}
            </span>
          </Td>
          <Td right>{fmtNum(f.szi)}</Td>
          <Td right>{fmtNum(f.rate)}</Td>
          <Td right className={signClass(f.usdc)}>
            {fmtNum(f.usdc, 4)}
          </Td>
        </tr>
      ))}
    </Table>
  );
}

export function BalancesTable({ rows: given }: { rows?: SpotBalance[] }) {
  const live = useAccount((s) => s.snap.balances);
  const rows = given ?? live;
  return (
    <Table
      empty={rows.length === 0 && "Kein Spot-Guthaben"}
      head={
        <>
          <Th>Coin</Th>
          <Th right>Gesamt</Th>
          <Th right>Verfügbar</Th>
          <Th right>In Orders</Th>
          <Th right>Wert (USD)</Th>
        </>
      }
    >
      {rows.map((b) => (
        <tr key={b.coin} className="hover:bg-hover">
          <Td>
            <span className="inline-flex items-center gap-1.5">
              <CoinIcon symbol={b.coin} size={14} />
              {b.coin}
            </span>
          </Td>
          <Td right>{fmtNum(b.total)}</Td>
          <Td right>{fmtNum(b.available)}</Td>
          <Td right>{fmtNum(b.hold)}</Td>
          <Td right>{fmtNum(b.usdValue, 2)}</Td>
        </tr>
      ))}
    </Table>
  );
}

export function OrderHistoryTable() {
  const active = useAccount((s) => s.snap.active?.user);
  const [rows, setRows] = useState<HistoricOrder[] | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const name = useDisplay();
  useEffect(() => {
    if (!active) return;
    let c = false;
    setRows(null);
    ipc
      .orderHistory()
      .then((r) => !c && setRows(r))
      .catch((e) => !c && setErr(errorText(e)));
    return () => {
      c = true;
    };
  }, [active]);
  if (err) return <Empty>{err}</Empty>;
  if (!rows) return <Empty>Lade Order-Historie…</Empty>;
  return (
    <Table
      empty={rows.length === 0 && "Keine Orders"}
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
      {rows.slice(0, 300).map((h) => (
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
  );
}

export function TwapTable({ rows: given }: { rows?: TwapView[] } = {}) {
  const live = useAccount((s) => s.snap.twaps);
  const rows = given ?? live;
  const canTrade = useAccount((s) => Boolean(s.snap.active?.canTrade));
  const name = useDisplay();
  return (
    <Table
      empty={rows.length === 0 && "Keine laufenden TWAPs"}
      head={
        <>
          <Th>Start</Th>
          <Th>Symbol</Th>
          <Th>Seite</Th>
          <Th right>Größe</Th>
          <Th right>Ausgeführt</Th>
          <Th right>Wert</Th>
          <Th right>Dauer</Th>
          <Th>Optionen</Th>
          <Th />
        </>
      }
    >
      {rows.map((t) => (
        <tr key={t.twapId} className="hover:bg-hover">
          <Td className="text-secondary">{fmtDateTime(t.started)}</Td>
          <Td>{name(t.marketId, t.coin)}</Td>
          <Td className={t.isBuy ? "text-long" : "text-short"}>{t.isBuy ? "Kauf" : "Verkauf"}</Td>
          <Td right>{fmtNum(t.sz)}</Td>
          <Td right>{fmtNum(t.executedSz)}</Td>
          <Td right>{fmtNum(t.executedNtl, 2)}</Td>
          <Td right>{t.minutes} min</Td>
          <Td className="text-secondary">{[t.reduceOnly && "Reduce-only", t.randomize && "Zufällig"].filter(Boolean).join(" · ")}</Td>
          <Td right>
            {canTrade && (
              <button
                className="text-secondary hover:text-short"
                onClick={() => void act("TWAP", () => ipc.twapCancel(t.marketId, t.twapId))}
              >
                Stoppen
              </button>
            )}
          </Td>
        </tr>
      ))}
    </Table>
  );
}
