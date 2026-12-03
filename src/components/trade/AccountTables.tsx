import { useEffect, useState } from "react";
import { CoinIcon } from "../CoinIcon";
import type { Fill, FundingPayment, HistoricOrder, OpenOrder, Position, SpotBalance, TwapView } from "../../bindings";
import { errorText, ipc } from "../../lib/ipc";
import { fmtDateTime, fmtNum, fmtPct, signClass } from "../../lib/format";
import { useAccount } from "../../stores/account";
import { useMarkets } from "../../stores/markets";
import { Empty } from "../ui";
import { act } from "../../lib/actions";
import { t } from "../../lib/i18n";
import { signed } from "./OrderHelp";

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

function TpslCell({ p, onEdit }: { p: Position; onEdit?: (p: Position) => void }) {
  const empty = !p.tp && !p.sl;
  const body = empty ? (
    <span className="text-muted">{onEdit ? t("TP/SL setzen") : "– / –"}</span>
  ) : (
    <>
      {p.tps.length > 1 ? (
        <span title={p.tps.map((x) => `${fmtNum(x.px)} · ${fmtNum(x.pct)} % · ${signed(x.pnl)}`).join("\n")}>
          {t("{n} TPs", { n: String(p.tps.length) })} <span className="text-long">({signed(p.tpPnl)})</span>
        </span>
      ) : p.tp ? (
        <span>
          {fmtNum(p.tp)} <span className="text-long">({signed(p.tpPnl)})</span>
        </span>
      ) : (
        <span className="text-muted">–</span>
      )}
      <span className="text-muted"> / </span>
      {p.sl ? (
        <span>
          {fmtNum(p.sl)} <span className={p.slPnl?.startsWith("-") ? "text-short" : "text-long"}>({signed(p.slPnl)})</span>
        </span>
      ) : (
        <span className="text-muted">–</span>
      )}
    </>
  );
  if (!onEdit) return body;
  return (
    <button
      onClick={() => onEdit(p)}
      title={t("Take Profit und Stop Loss setzen oder ändern")}
      className="rounded-control px-1 underline decoration-strong decoration-dotted underline-offset-2 hover:bg-hover hover:decoration-secondary"
    >
      {body}
    </button>
  );
}

export function PositionsTable({
  actions,
  onTpsl,
  rows: given,
}: {
  actions?: (p: Position) => React.ReactNode;
  onTpsl?: (p: Position) => void;
  rows?: Position[];
}) {
  const live = useAccount((s) => s.snap.positions);
  const rows = given ?? live;
  const ctxs = useMarkets((s) => s.ctxs);
  const name = useDisplay();
  return (
    <Table
      empty={rows.length === 0 && t("Keine offenen Positionen")}
      head={
        <>
          <Th>Symbol</Th>
          <Th right>{t("Größe")}</Th>
          <Th right>{t("Wert")}</Th>
          <Th right>{t("Einstieg")}</Th>
          <Th right>Mark</Th>
          <Th right>{t("Liq.-Preis")}</Th>
          <Th right>Margin</Th>
          <Th right>PnL (ROE)</Th>
          <Th right>Funding</Th>
          <Th right>{t("TP / SL (Gewinn/Verlust)")}</Th>
          {actions && <Th />}
        </>
      }
    >
      {rows.map((p) => (
        <tr key={p.marketId} className="hover:bg-hover">
          <Td>
            <span className={p.isLong ? "text-long" : "text-short"}>{name(p.marketId, p.coin)}</span>{" "}
            <span className="text-muted">
              {p.leverage}x {p.isCross ? "Cross" : t("Isoliert")}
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
            <TpslCell p={p} onEdit={onTpsl} />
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
      empty={rows.length === 0 && t("Keine offenen Orders")}
      head={
        <>
          <Th>{t("Zeit")}</Th>
          <Th>Symbol</Th>
          <Th>{t("Typ")}</Th>
          <Th>{t("Seite")}</Th>
          <Th right>{t("Preis")}</Th>
          <Th right>{t("Größe")}</Th>
          <Th right>{t("Gefüllt")}</Th>
          <Th right>Trigger</Th>
          <Th>{t("Optionen")}</Th>
          {actions && <Th />}
        </>
      }
    >
      {rows.map((o) => (
        <tr key={o.oid} className="hover:bg-hover">
          <Td className="text-secondary">{fmtDateTime(o.timestamp)}</Td>
          <Td>{name(o.marketId, o.coin)}</Td>
          <Td>{o.orderType}</Td>
          <Td className={o.isBuy ? "text-long" : "text-short"}>{o.isBuy ? t("Kauf") : t("Verkauf")}</Td>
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
      empty={rows.length === 0 && t("Noch keine Trades")}
      head={
        <>
          <Th>{t("Zeit")}</Th>
          <Th>Symbol</Th>
          <Th>{t("Richtung")}</Th>
          <Th right>{t("Preis")}</Th>
          <Th right>{t("Größe")}</Th>
          <Th right>{t("Wert")}</Th>
          <Th right>{t("Gebühr")}</Th>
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
      empty={rows.length === 0 && t("Keine Funding-Zahlungen")}
      head={
        <>
          <Th>{t("Zeit")}</Th>
          <Th>Coin</Th>
          <Th right>{t("Positionsgröße")}</Th>
          <Th right>Rate</Th>
          <Th right>{t("Zahlung (USDC)")}</Th>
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
      empty={rows.length === 0 && t("Kein Spot-Guthaben")}
      head={
        <>
          <Th>Coin</Th>
          <Th right>{t("Gesamt")}</Th>
          <Th right>{t("Verfügbar")}</Th>
          <Th right>{t("In Orders")}</Th>
          <Th right>{t("Wert (USD)")}</Th>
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
  if (!rows) return <Empty>{t("Lade Order-Historie…")}</Empty>;
  return (
    <Table
      empty={rows.length === 0 && t("Keine Orders")}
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
      {rows.slice(0, 300).map((h) => (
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
  );
}

export function TwapTable({ rows: given }: { rows?: TwapView[] } = {}) {
  const live = useAccount((s) => s.snap.twaps);
  const rows = given ?? live;
  const canTrade = useAccount((s) => Boolean(s.snap.active?.canTrade));
  const name = useDisplay();
  return (
    <Table
      empty={rows.length === 0 && t("Keine laufenden TWAPs")}
      head={
        <>
          <Th>Start</Th>
          <Th>Symbol</Th>
          <Th>{t("Seite")}</Th>
          <Th right>{t("Größe")}</Th>
          <Th right>{t("Ausgeführt")}</Th>
          <Th right>{t("Wert")}</Th>
          <Th right>{t("Dauer")}</Th>
          <Th>{t("Optionen")}</Th>
          <Th />
        </>
      }
    >
      {rows.map((tw) => (
        <tr key={tw.twapId} className="hover:bg-hover">
          <Td className="text-secondary">{fmtDateTime(tw.started)}</Td>
          <Td>{name(tw.marketId, tw.coin)}</Td>
          <Td className={tw.isBuy ? "text-long" : "text-short"}>{tw.isBuy ? t("Kauf") : t("Verkauf")}</Td>
          <Td right>{fmtNum(tw.sz)}</Td>
          <Td right>{fmtNum(tw.executedSz)}</Td>
          <Td right>{fmtNum(tw.executedNtl, 2)}</Td>
          <Td right>{tw.minutes} min</Td>
          <Td className="text-secondary">{[tw.reduceOnly && "Reduce-only", tw.randomize && t("Zufällig")].filter(Boolean).join(" · ")}</Td>
          <Td right>
            {canTrade && (
              <button
                className="text-secondary hover:text-short"
                onClick={() => void act("TWAP", () => ipc.twapCancel(tw.marketId, tw.twapId))}
              >
                {t("Stoppen")}
              </button>
            )}
          </Td>
        </tr>
      ))}
    </Table>
  );
}
