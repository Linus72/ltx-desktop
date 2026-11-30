import { useMemo, useState } from "react";
import { CoinIcon } from "../components/CoinIcon";
import { Trash2 } from "lucide-react";
import { errorText, ipc } from "../lib/ipc";
import { fmtDateTime, fmtNum } from "../lib/format";
import { useAlerts } from "../stores/alerts";
import { useMarkets } from "../stores/markets";
import { useNotices } from "../stores/notices";
import { useSettings } from "../stores/settings";
import { Button, Checkbox, NumberInput } from "../components/ui";
import { Table, Td, Th } from "../components/trade/AccountTables";
import { t } from "../lib/i18n";

export function AlertsPage() {
  const list = useAlerts((s) => s.list);
  const markets = useMarkets((s) => s.markets);
  const byId = useMarkets((s) => s.byId);
  const ctxs = useMarkets((s) => s.ctxs);
  const settings = useSettings((s) => s.s);
  const save = useSettings((s) => s.save);
  const [q, setQ] = useState("");
  const [marketId, setMarketId] = useState("perp:BTC");
  const [price, setPrice] = useState("");
  const [note, setNote] = useState("");
  const options = useMemo(
    () =>
      markets
        .filter((m) => !m.delisted && (!q || m.display.toLowerCase().includes(q.toLowerCase())))
        .slice(0, 200),
    [markets, q],
  );
  const add = async () => {
    try {
      await ipc.addAlert(marketId, price, note);
      setPrice("");
      setNote("");
    } catch (e) {
      useNotices.getState().push({ level: "error", title: t("Preisalarm"), body: errorText(e) });
    }
  };
  const sorted = [...list].sort((a, b) => Number(b.active) - Number(a.active) || b.createdAt - a.createdAt);

  return (
    <div className="flex h-full min-h-0 flex-col gap-px bg-hairline">
      <div className="flex flex-wrap items-end gap-2 bg-panel p-3">
        <label className="flex flex-col gap-1">
          <span className="text-label text-muted">{t("Markt")}</span>
          <div className="flex gap-1">
            <input
              value={q}
              onChange={(e) => setQ(e.target.value)}
              placeholder={t("Suchen")}
              className="h-input w-28 rounded-control border border-hairline bg-elevated px-2 text-input outline-none focus:border-accent"
            />
            <select
              value={marketId}
              onChange={(e) => setMarketId(e.target.value)}
              className="h-input w-56 rounded-control border border-hairline bg-elevated px-2 text-input outline-none"
            >
              {options.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.display}
                  {m.dex ? ` (${m.dex})` : ""}
                </option>
              ))}
            </select>
          </div>
        </label>
        <div className="w-40">
          <span className="text-label text-muted">Mark: {fmtNum(ctxs[marketId]?.markPx ?? null)}</span>
          <NumberInput value={price} onChange={setPrice} placeholder={t("Preis")} />
        </div>
        <input
          value={note}
          onChange={(e) => setNote(e.target.value)}
          placeholder={t("Notiz (optional)")}
          className="h-input w-64 rounded-control border border-hairline bg-elevated px-2 text-input outline-none focus:border-accent"
        />
        <Button variant="primary" disabled={!price} onClick={add}>
          {t("Alarm anlegen")}
        </Button>
        <div className="ml-auto">
          <Checkbox
            checked={settings?.alertNotify ?? true}
            onChange={(v) => void save({ alertNotify: v })}
            label={t("macOS-Benachrichtigung")}
          />
        </div>
      </div>
      <div className="min-h-0 flex-1 overflow-auto bg-panel">
        <Table
          empty={sorted.length === 0 && t("Keine Preisalarme")}
          head={
            <>
              <Th>{t("Markt")}</Th>
              <Th>{t("Bedingung")}</Th>
              <Th right>Mark</Th>
              <Th>{t("Notiz")}</Th>
              <Th>{t("Angelegt")}</Th>
              <Th>Status</Th>
              <Th />
            </>
          }
        >
          {sorted.map((a) => (
            <tr key={a.id} className="hover:bg-hover">
              <Td>
                <span className="inline-flex items-center gap-1.5">
                  <CoinIcon symbol={byId[a.marketId]?.base ?? a.marketId} size={14} />
                  {byId[a.marketId]?.display ?? a.marketId}
                </span>
              </Td>
              <Td>
                Mark {a.above ? "≥" : "≤"} {fmtNum(a.price)}
              </Td>
              <Td right>{fmtNum(ctxs[a.marketId]?.markPx ?? null)}</Td>
              <Td className="text-secondary">{a.note}</Td>
              <Td className="text-secondary">{fmtDateTime(a.createdAt)}</Td>
              <Td className={a.active ? "text-info" : "text-warning"}>
                {a.active ? t("aktiv") : t("ausgelöst {time}", { time: a.triggeredAt ? fmtDateTime(a.triggeredAt) : "" })}
              </Td>
              <Td right>
                <button aria-label={t("Alarm löschen")} onClick={() => void ipc.deleteAlert(a.id)} className="text-secondary hover:text-short">
                  <Trash2 size={14} strokeWidth={1.75} />
                </button>
              </Td>
            </tr>
          ))}
        </Table>
      </div>
    </div>
  );
}
