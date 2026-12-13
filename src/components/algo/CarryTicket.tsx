import { useEffect, useState } from "react";
import type { CarryMarket, CarryQuote, StopMode } from "../../bindings";
import { errorText, ipc } from "../../lib/ipc";
import { act } from "../../lib/actions";
import { t } from "../../lib/i18n";
import { fmtNum, fmtPct, signClass } from "../../lib/format";
import { useSettings } from "../../stores/settings";
import { useRisk } from "../../stores/risk";
import { Button, NumberInput, Row, Segmented } from "../ui";
import { PairList, useDebounced } from "./PairTicket";

export function CarryTicket() {
  const stopDefault = useSettings((s) => s.s?.pro.stopMode ?? "exchange");
  const requireStop = useRisk((s) => s.status?.rules.requireStop ?? false);
  const [markets, setMarkets] = useState<CarryMarket[]>([]);
  const [perp, setPerp] = useState("");
  const [notional, setNotional] = useState("1000");
  const [stop, setStop] = useState("");
  const [mode, setMode] = useState<StopMode | null>(null);
  const [q, setQ] = useState<CarryQuote | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const key = useDebounced(`${perp}|${notional}`);
  const m = markets.find((x) => x.perpId === perp);

  useEffect(() => {
    void ipc.carryMarkets().then((l) => {
      setMarkets(l);
      if (l.length) setPerp((cur) => cur || l[0]!.perpId);
    });
  }, []);

  useEffect(() => {
    const cut = key.lastIndexOf("|");
    const [qPerp, qNotional] = [key.slice(0, cut), key.slice(cut + 1)];
    if (!qPerp || !Number(qNotional)) {
      setQ(null);
      return;
    }
    let live = true;
    const run = () =>
      ipc
        .carryQuote(qPerp, qNotional)
        .then((r) => {
          if (!live) return;
          setQ(r);
          setErr(null);
        })
        .catch((e) => live && setErr(errorText(e)));
    void run();
    const t = setInterval(run, 15000);
    return () => {
      live = false;
      clearInterval(t);
    };
  }, [key]);

  const suggest = q?.stopSuggestPct;
  useEffect(() => {
    if (suggest) setStop((cur) => cur || suggest);
  }, [suggest]);

  const missingStop = requireStop && !stop.trim();

  return (
    <div className="flex min-h-0 flex-1 gap-3">
      <div className="flex w-80 shrink-0 flex-col gap-2 overflow-y-auto">
        <label className="flex h-input items-center gap-2 rounded-control border border-hairline bg-elevated px-2">
          <span className="text-label text-muted">{t("Markt")}</span>
          <select value={perp} onChange={(e) => setPerp(e.target.value)} className="flex-1 bg-transparent text-right text-input outline-none">
            {markets.map((x) => (
              <option key={x.perpId} value={x.perpId}>
                {x.coin}
              </option>
            ))}
          </select>
        </label>
        <NumberInput label="Notional" value={notional} onChange={setNotional} suffix="USD" />
        <div className="flex flex-col gap-1 rounded-control bg-elevated p-2 text-data">
          <Row label={t("Spot-Mid / Perp-Mark")} value={`${fmtNum(q?.spotMid)} / ${fmtNum(q?.perpMark)}`} />
          <Row label="Basis" value={<span className={signClass(q?.basisPct)}>{fmtPct(q?.basisPct, 3)}</span>} />
          <Row label={t("Funding p. a. aktuell")} value={<span className={signClass(q?.fundingApr)}>{fmtPct(q?.fundingApr)}</span>} />
          <Row label={t("Funding p. a. vorhergesagt")} value={<span className={signClass(q?.predictedApr)}>{fmtPct(q?.predictedApr)}</span>} />
          <Row label={t("Menge je Leg")} value={`${fmtNum(q?.size)} ${m?.coin ?? ""}`} />
          <Row label={t("Hebel Perp")} value={q ? `${q.leverage}x` : "–"} />
          {err && <span className="text-label text-short">{err}</span>}
        </div>
        <NumberInput label={t("Stop Perp-Short")} value={stop} onChange={setStop} suffix="%" placeholder={q?.stopSuggestPct ?? ""} />
        {q?.stopSuggestPct && (
          <span className="text-label text-muted">{t("Vorschlag: {pct} % über Einstieg, mit Abstand zur Liquidation beim aktuellen Hebel", { pct: q.stopSuggestPct })}</span>
        )}
        <Segmented
          options={[
            { id: "exchange", label: t("Stop an der Börse") },
            { id: "stealth", label: "Stealth" },
          ]}
          value={mode ?? stopDefault}
          onChange={setMode}
        />
        <p className="text-label text-muted">{t("Spot kaufen, Perp shorten, gleiche Menge. Das Spot-Leg hat keinen Stop. Die Stop-Pflicht gilt für den Perp-Short.")}</p>
        {missingStop && <span className="text-label text-warning">{t("Stop-Pflicht aktiv: Stop für den Perp-Short nötig")}</span>}
        <Button
          variant="primary"
          disabled={!m || !q?.size || missingStop}
          onClick={() =>
            m &&
            act(t("Carry eröffnet"), () =>
              ipc.pairOpen({
                kind: "carry",
                a: m.spotId,
                b: m.perpId,
                longA: true,
                notional,
                ratio: "notional",
                stopPctA: null,
                stopPctB: stop.trim() ? stop : null,
                stopMode: mode ?? stopDefault,
              }),
            )
          }
        >
          {t("Carry eröffnen")}
        </Button>
      </div>
      <div className="flex min-h-0 flex-1 flex-col">
        <PairList kind="carry" />
      </div>
    </div>
  );
}
