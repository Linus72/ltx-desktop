import { useEffect, useRef, useState } from "react";
import { useNav } from "../../stores/nav";
import { Crosshair, Gauge, Layers3, Timer, Wallet, Zap } from "lucide-react";
import type { OrderDraft, OrderKind, OrderPreview, Side } from "../../bindings";
import { ipc } from "../../lib/ipc";
import { act } from "../../lib/actions";
import { t } from "../../lib/i18n";
import { useAccount } from "../../stores/account";
import { useSettings } from "../../stores/settings";
import { LeverageDialog } from "./LeverageDialog";
import { ConfirmOrderDialog } from "./ConfirmOrderDialog";
import { fmtNum } from "../../lib/format";
import { useMarkets } from "../../stores/markets";
import { GuideButton, InfoTip, Labeled, Outcome, helpText } from "./OrderHelp";
import { useTrade } from "../../stores/trade";
import { useOrderForm } from "../../stores/orderForm";
import { Button, Checkbox, NumberInput, Row, Segmented } from "../ui";
import { Slider } from "../Slider";
import { buildDraft } from "./draft";
import { AutomationsSection } from "./Automations";
import { ProLocked } from "../license/ProGate";
import { useLicensed } from "../../stores/license";
import { RiskSizeBlock } from "../risk/RiskSizeBlock";
import { TpLevelsEditor, TpLevelsList } from "./TpLevels";
import { ChecklistGate, LockCard } from "../risk/RiskGuard";
import { useRisk } from "../../stores/risk";

type Tab = "limit" | "market" | "trigger" | "scale" | "twap";
const TRIGGER_KINDS: { id: OrderKind; label: string }[] = [
  { id: "stopMarket", label: "Stop Market" },
  { id: "stopLimit", label: "Stop Limit" },
  { id: "takeMarket", label: "Take Profit Market" },
  { id: "takeLimit", label: "Take Profit Limit" },
];

function tabOf(k: OrderKind): Tab {
  if (k === "limit" || k === "market" || k === "scale" || k === "twap") return k;
  return "trigger";
}

export function OrderPanel({ kind: mkind, marketId }: { kind: "perp" | "spot"; marketId: string }) {
  const f = useOrderForm();
  const market = useMarkets((s) => s.byId[marketId]);
  const picked = useTrade((s) => s.picked);
  const active = useAccount((s) => s.snap.active);
  const asset = useAccount((s) => (s.snap.asset?.coin === market?.coin ? s.snap.asset : null));
  const position = useAccount((s) => s.snap.positions.find((p) => p.marketId === marketId));
  const oneClick = useSettings((s) => s.s?.oneClick ?? false);
  const defaultStopMode = useSettings((s) => s.s?.pro.stopMode ?? "exchange");
  const licensedNow = useLicensed();
  const saveSettings = useSettings((s) => s.save);
  const [levOpen, setLevOpen] = useState(false);
  const [confirm, setConfirm] = useState<{ draft: OrderDraft; preview: OrderPreview } | null>(null);
  const [sending, setSending] = useState(false);
  const risk = useRisk((s) => s.status);
  const cross = asset ? asset.isCross : market?.marginRule === "normal";
  const leverage = asset?.leverage ?? position?.leverage ?? 1;
  const canTrade = Boolean(active?.canTrade) && !market?.delisted && market?.kind !== "outcome";
  const locked = Boolean(risk?.lock && risk.lock.until > Date.now());
  const gated = mkind === "perp" && !f.reduceOnly && (locked || (Boolean(risk?.rules.checklistOn) && !risk?.checklistReady));
  const tradeHint = market?.kind === "outcome" ? t("Outcome-Märkte sind nur zur Anzeige freigeschaltet") : !active ? t("Kein Konto verbunden") : !active.canTrade ? t("Konto kann nicht handeln (nur lesen oder Agent-Key fehlt)") : undefined;

  const send = async (draft: OrderDraft) => {
    setSending(true);
    const r = await act("Order", () => ipc.placeOrder(draft));
    setSending(false);
    if (r?.ok) f.set({ size: "", sizePct: 0 });
  };
  const submit = (side: Side) => {
    const preview = side === "buy" ? f.previews.buy : f.previews.sell;
    if (!preview || preview.errors.length) return;
    const draft = buildDraft(useOrderForm.getState(), marketId, side);
    if (oneClick) void send(draft);
    else setConfirm({ draft, preview });
  };
  const sizeRef = useRef<HTMLInputElement>(null);
  const priceRef = useRef<HTMLInputElement>(null);
  const tab = tabOf(f.kind);
  const hasPx = f.kind === "limit" || f.kind === "stopLimit" || f.kind === "takeLimit";
  const hasTrigger = tab === "trigger";

  useEffect(() => {
    if (!picked) return;
    const form = useOrderForm.getState();
    const withPx = form.kind === "limit" || form.kind === "stopLimit" || form.kind === "takeLimit";
    if (form.kind === "market") form.set({ kind: "limit", px: picked.px });
    else if (tabOf(form.kind) === "trigger" && !withPx) form.set({ triggerPx: picked.px });
    else form.set({ px: picked.px });
    priceRef.current?.focus();
  }, [picked]);

  const pickedSize = useTrade((s) => s.pickedSize);
  useEffect(() => {
    if (!pickedSize) return;
    useOrderForm.getState().set({ size: pickedSize.sz, sizeUnit: "base", sizePct: 0 });
    sizeRef.current?.focus();
  }, [pickedSize]);

  const formKey = JSON.stringify([f.kind, f.tif, f.px, f.triggerPx, f.size, f.sizeUnit, f.sizePct, f.reduceOnly, f.tpsl, f.tps, f.sl, f.stopMode, f.auto, f.targets, f.scaleStart, f.scaleEnd, f.scaleCount, f.scaleSkew, f.twapMinutes, f.twapRandomize]);
  useEffect(() => {
    if (!marketId) return;
    const t = setTimeout(async () => {
      const st = useOrderForm.getState();
      const [buy, sell] = await Promise.all(
        (["buy", "sell"] as Side[]).map((side) => ipc.previewOrder(buildDraft(st, marketId, side)).catch(() => null)),
      );
      useOrderForm.getState().set({ previews: { buy: buy ?? null, sell: sell ?? null } });
    }, 60);
    return () => clearTimeout(t);
  }, [formKey, marketId]);

  const tpslPv = f.tpsl ? ([f.previews.buy, f.previews.sell].find((p) => p && (p.tpPnl != null || p.slPnl != null)) ?? null) : null;
  const tpslShort = tpslPv !== null && tpslPv === f.previews.sell;
  const multiTp = f.tps.length > 1;
  const multiAllowed = f.kind === "market" || f.kind === "limit";
  const pv: OrderPreview | null = tpslPv ?? f.previews.buy;
  const liq =
    mkind !== "perp" ? null : tpslPv ? (
      fmtNum(tpslPv.liqPx)
    ) : !f.previews.buy?.liqPx && !f.previews.sell?.liqPx ? (
      "–"
    ) : (
      <>
        <span className="text-long">{fmtNum(f.previews.buy?.liqPx)}</span>
        <span className="text-muted"> / </span>
        <span className="text-short">{fmtNum(f.previews.sell?.liqPx)}</span>
      </>
    );
  const unitLabel = f.sizeUnit === "base" ? (market?.base ?? "") : mkind === "spot" ? (market?.quote ?? "") : "USD";

  return (
    <div className="@container flex flex-col gap-3 p-3">
      {mkind === "perp" && (
        <div className="flex flex-col gap-1">
        <div className="flex items-center justify-between text-label text-muted">
          <Labeled k="marginMode" align="start">{t("Margin-Modus")}</Labeled>
          <Labeled k="leverage">{t("Hebel")}</Labeled>
        </div>
        <div className="flex gap-2">
          <Segmented
            className="flex-1"
            value={cross ? "cross" : "isolated"}
            onChange={(v) => {
              if (!market || !canTrade) return;
              void act(t("Margin-Modus"), () => ipc.setLeverage(market.id, leverage, v === "cross"));
            }}
            options={[
              { id: "cross", label: "Cross", disabled: market?.marginRule !== "normal" || !canTrade },
              { id: "isolated", label: "Isolated", disabled: !canTrade },
            ]}
          />
          <Button
            variant="outline"
            className="h-input w-16 tnum"
            disabled={!canTrade}
            title={tradeHint ?? t("Hebel ändern")}
            onClick={() => setLevOpen(true)}
          >
            {leverage}x
          </Button>
        </div>
        </div>
      )}
      <div className="flex justify-between gap-2 text-data hairline-b @min-[330px]:justify-start @min-[330px]:gap-3" role="tablist">
        {(
          [
            ["limit", "Limit", Crosshair],
            ["market", "Market", Zap],
            ["trigger", "Trigger", Gauge],
            ["scale", "Scale", Layers3],
            ["twap", "TWAP", Timer],
          ] as [Tab, string, typeof Zap][]
        ).map(([id, label, Icon]) => (
          <button
            key={id}
            role="tab"
            aria-selected={tab === id}
            onClick={() => f.set({ kind: id === "trigger" ? "stopMarket" : id })}
            title={label}
            className={`relative flex items-center gap-1 whitespace-nowrap pb-1.5 ${tab === id ? "text-primary" : "text-secondary hover:text-primary"}`}
          >
            <Icon size={12} strokeWidth={1.75} className={`hidden @min-[330px]:block ${tab === id ? "text-accent" : ""}`} />
            {label}
            {tab === id && <span className="absolute inset-x-0 -bottom-px h-px bg-accent" />}
          </button>
        ))}
        <span className="ml-auto" />
        <GuideButton />
      </div>
      <p className="-mt-1 text-label leading-4 text-muted">{helpText(tab)}</p>
      {hasTrigger && (
        <select
          aria-label={t("Trigger-Typ")}
          value={f.kind}
          onChange={(e) => f.set({ kind: e.target.value as OrderKind })}
          className="h-input rounded-control border border-hairline bg-elevated px-2 text-input text-primary outline-none"
        >
          {TRIGGER_KINDS.map((k) => (
            <option key={k.id} value={k.id}>
              {k.label}
            </option>
          ))}
        </select>
      )}
      {hasTrigger && (
        <NumberInput label="Trigger" value={f.triggerPx} onChange={(v) => f.set({ triggerPx: v })} suffix={market?.quote} rounded={pv?.triggerPx} />
      )}
      {hasPx && (
        <NumberInput
          id="order-price"
          ref={priceRef}
          label={t("Preis")}
          value={f.px}
          onChange={(v) => f.set({ px: v })}
          suffix={market?.quote}
          rounded={pv?.px}
        />
      )}
      {f.kind === "scale" && (
        <div className="grid grid-cols-2 gap-2">
          <NumberInput label={t("Von")} value={f.scaleStart} onChange={(v) => f.set({ scaleStart: v })} />
          <NumberInput label={t("Bis")} value={f.scaleEnd} onChange={(v) => f.set({ scaleEnd: v })} />
          <NumberInput label={t("Anzahl")} value={f.scaleCount} onChange={(v) => f.set({ scaleCount: v })} />
          <NumberInput label="Skew" value={f.scaleSkew} onChange={(v) => f.set({ scaleSkew: v })} />
        </div>
      )}
      {f.kind === "twap" && (
        <div className="grid grid-cols-2 items-center gap-2">
          <NumberInput label={t("Minuten")} value={f.twapMinutes} onChange={(v) => f.set({ twapMinutes: v })} />
          <Checkbox checked={f.twapRandomize} onChange={(v) => f.set({ twapRandomize: v })} label={t("Zufällig")} />
        </div>
      )}
      <NumberInput
        id="order-size"
        ref={sizeRef}
        label={t("Größe")}
        value={f.sizePct > 0 ? "" : f.size}
        placeholder={f.sizePct > 0 ? `${f.sizePct} %` : undefined}
        onChange={(v) => f.set({ size: v, sizePct: 0 })}
        rounded={f.sizeUnit === "base" ? pv?.sz : null}
        suffix={
          <button
            className="text-secondary hover:text-primary"
            onClick={(e) => {
              e.preventDefault();
              f.set({ sizeUnit: f.sizeUnit === "base" ? "quote" : "base", size: "" });
            }}
          >
            {unitLabel} ⇄
          </button>
        }
      />
      <Slider value={f.sizePct} onChange={(v) => f.set({ sizePct: v })} label={t("Anteil am verfügbaren Guthaben")} />
      {asset && (
        <div className="-mt-1 flex justify-between text-label text-muted tnum">
          <span>{t("Max. Kauf {size}", { size: fmtNum(asset.maxTradeSzs[0]) })}</span>
          <span>{t("Max. Verkauf {size}", { size: fmtNum(asset.maxTradeSzs[1]) })}</span>
        </div>
      )}
      {mkind === "perp" && (
        <div className="flex flex-col gap-2 rounded-control border border-hairline p-2">
          <Checkbox
            checked={f.tpsl}
            onChange={(v) => f.set({ tpsl: v })}
            label={
              <Labeled k="tpsl" align="start">
                <span className="text-data font-medium text-primary">Take Profit / Stop Loss</span>
              </Labeled>
            }
          />
          {f.tpsl && (
            <>
              <div className={multiTp ? "flex flex-col gap-2" : "grid grid-cols-2 items-start gap-2"}>
                <TpLevelsEditor rows={f.tps} onChange={(tps) => f.set({ tps })} rounded={pv?.tp} allowMulti={multiAllowed} />
                <NumberInput label="SL" value={f.sl} onChange={(v) => f.set({ sl: v })} rounded={pv?.sl} />
              </div>
              {tpslPv ? (
                <div className="flex flex-col gap-1 rounded-control bg-elevated p-2">
                  {tpslPv.tpLevels.length > 0 && <TpLevelsList levels={tpslPv.tpLevels} />}
                  <Outcome
                    label={tpslPv.tpLevels.length > 0 ? t("Gewinn, wenn alle TPs greifen") : t("Gewinn bei TP")}
                    pnl={tpslPv.tpPnl}
                    roe={tpslPv.tpRoe}
                  />
                  <Outcome label={t("Verlust bei SL")} pnl={tpslPv.slPnl} roe={tpslPv.slRoe} />
                  {tpslPv.rewardRisk && (
                    <Row
                      className="text-label"
                      label={<Labeled k="rr" align="start">{t("Chance zu Risiko")}</Labeled>}
                      value={`1 : ${fmtNum(tpslPv.rewardRisk, 2)}`}
                    />
                  )}
                  <span className="text-label text-muted">
                    {tpslShort ? t("Für einen Short, vor Gebühren. Prozent auf die Margin.") : t("Für einen Long, vor Gebühren. Prozent auf die Margin.")}
                  </span>
                  {multiTp && f.kind === "limit" && (
                    <span className="text-label text-muted">
                      {t("Bei einer Limit-Order setzt LTX die TPs, sobald sie ausgeführt ist. Bis dahin muss LTX geöffnet bleiben. Der Stop-Loss liegt sofort bei Hyperliquid.")}
                    </span>
                  )}
                </div>
              ) : (
                <span className="text-label text-muted">
                  {t("TP über dem Preis und SL darunter ergibt einen Long, umgekehrt einen Short. Gewinn und Verlust erscheinen hier, sobald eine Größe gesetzt ist.")}
                </span>
              )}
            </>
          )}
          {f.tpsl && !f.reduceOnly && f.kind !== "twap" && licensedNow && (
            <Segmented
              value={f.stopMode ?? defaultStopMode}
              onChange={(v) => f.set({ stopMode: v })}
              options={[
                { id: "exchange", label: t("Stop an der Börse") },
                { id: "stealth", label: t("Stealth-Stop") },
              ]}
            />
          )}
        </div>
      )}
      {mkind === "perp" && f.tpsl && !f.reduceOnly && f.kind !== "twap" && (licensedNow ? <AutomationsSection /> : <ProLocked what={t("Stealth-Stops, Automationen und Bracket-Ziele")} compact />)}
      {mkind === "perp" && <RiskSizeBlock marketId={marketId} />}
      {mkind === "perp" && (
        <Checkbox
          checked={f.reduceOnly}
          onChange={(v) => f.set({ reduceOnly: v })}
          label={<Labeled k="reduceOnly" align="start">Reduce-only</Labeled>}
        />
      )}
      {f.kind === "limit" && (
        <div className="flex items-center gap-2">
          <span className="shrink-0 text-label text-muted">
            <Labeled k="tif" align="start">{t("Gültigkeit")}</Labeled>
          </span>
          <Segmented
            className="flex-1"
            value={f.tif}
            onChange={(v) => f.set({ tif: v })}
            options={[
              { id: "Gtc", label: "GTC" },
              { id: "Ioc", label: "IOC" },
              { id: "Alo", label: "Post-only" },
            ]}
          />
        </div>
      )}
      <div className="flex flex-col gap-1 rounded-control bg-elevated p-2">
        <Row
          label={<Labeled k="value" align="start">{t("Wert")}</Labeled>}
          value={pv?.notional ? `${fmtNum(pv.notional)} ${mkind === "spot" ? market?.quote : "USD"}` : "–"}
        />
        {f.kind === "market" && <Row label={t("Ø Preis (geschätzt)")} value={fmtNum(pv?.estPx)} />}
        {f.kind === "market" && <Row label={t("Slippage (geschätzt)")} value={pv?.slippagePct ? `${pv.slippagePct}%` : "–"} />}
        {mkind === "perp" && <Row label={<Labeled k="margin" align="start">Margin</Labeled>} value={fmtNum(pv?.margin, 2)} />}
        {mkind === "perp" && <Row label={<Labeled k="liq" align="start">{t("Liq.-Preis (geschätzt)")}</Labeled>} value={liq} />}
        {pv?.stopMode === "stealth" && pv.emergencyPx && (
          <>
            <Row label={t("Notfall-Stop (Börse)")} value={fmtNum(pv.emergencyPx)} />
            <Row
              label={t("Verlust am Notfall-Stop")}
              value={`${fmtNum(pv.emergencyLossUsd, 2)} USD${pv.emergencyR ? ` · ${pv.emergencyR} R` : ""}`}
            />
            {pv.liqGapPct && <Row label={t("Abstand zur Liquidation")} value={`${pv.liqGapPct}%`} />}
          </>
        )}
        <Row label={<Labeled k="fee" align="start">{t("Gebühr (max.)")}</Labeled>} value={fmtNum(pv?.fee, 4)} />
        {pv?.legs.length ? <Row label="Orders" value={pv.legs.length} /> : null}
      </div>
      {(pv?.errors.length ?? 0) > 0 && (f.size !== "" || f.sizePct > 0) && (
        <div className="text-label text-warning">{pv!.errors[0]}</div>
      )}
      {pv?.warnings.map((w) => (
        <div key={w} className="text-label text-muted">
          {w}
        </div>
      ))}
      {mkind === "perp" && risk && locked && <LockCard status={risk} />}
      {mkind === "perp" && <ChecklistGate />}
      {!active ? (
        <button
          onClick={() => useNav.getState().goSettings("wallets")}
          className="flex h-10 items-center justify-center gap-2 rounded-control bg-accent text-nav font-semibold text-accent-on glow-accent transition-opacity hover:opacity-90"
        >
          <Wallet size={16} strokeWidth={2} /> {t("Wallet verbinden")}
        </button>
      ) : (
      <div className="grid grid-cols-2 gap-2">
        <Button
          variant="long"
          className="h-10 text-nav"
          disabled={!canTrade || sending || gated || !f.previews.buy || f.previews.buy.errors.length > 0}
          title={tradeHint ?? f.previews.buy?.errors[0]}
          onClick={() => submit("buy")}
        >
          {mkind === "perp" ? t("Kaufen / Long") : t("Kaufen")}
        </Button>
        <Button
          variant="short"
          className="h-10 text-nav"
          disabled={!canTrade || sending || gated || !f.previews.sell || f.previews.sell.errors.length > 0}
          title={tradeHint ?? f.previews.sell?.errors[0]}
          onClick={() => submit("sell")}
        >
          {mkind === "perp" ? t("Verkaufen / Short") : t("Verkaufen")}
        </Button>
      </div>
      )}
      <div className="flex items-center justify-between">
        <Checkbox checked={oneClick} onChange={(v) => void saveSettings({ oneClick: v })} label={t("One-Click-Modus")} />
        <InfoTip k="oneClick" />
      </div>
      {levOpen && market && <LeverageDialog market={market} current={leverage} cross={cross} onClose={() => setLevOpen(false)} />}
      {confirm && market && (
        <ConfirmOrderDialog
          market={market}
          draft={confirm.draft}
          preview={confirm.preview}
          onClose={() => setConfirm(null)}
          onConfirm={() => {
            const d = confirm.draft;
            setConfirm(null);
            void send(d);
          }}
        />
      )}
    </div>
  );
}
