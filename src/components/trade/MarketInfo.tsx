import type { ReactNode } from "react";
import { FileText } from "lucide-react";
import { useMarkets } from "../../stores/markets";
import { useTrade } from "../../stores/trade";
import { useAccount } from "../../stores/account";
import { fmtCompact, fmtNum, fmtPct, signClass } from "../../lib/format";
import { t } from "../../lib/i18n";
import { Row } from "../ui";
import { useFundingCountdown } from "./MarketHeader";

const lot = (dp: number) => (dp <= 0 ? "1" : `0.${"0".repeat(dp - 1)}1`);

function rate(f: string | undefined) {
  if (!f) return "–";
  return `${(Number(f) * 100).toFixed(4).replace(/\.?0+$/, "")}%`;
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1.5">
      <span className="text-[10px] font-medium uppercase tracking-wider text-muted">{title}</span>
      {children}
    </div>
  );
}

export function MarketInfo({ kind, marketId }: { kind: "perp" | "spot"; marketId: string }) {
  const m = useMarkets((s) => s.byId[marketId]);
  const live = useTrade((s) => (s.feedMarket === marketId ? s.ctx : null));
  const fallback = useMarkets((s) => s.ctxs[marketId]);
  const ctx = live ?? fallback;
  const tick = useTrade((s) => (s.feedMarket === marketId ? s.steps[0] : undefined));
  const fees = useAccount((s) => s.snap.fees);
  const countdown = useFundingCountdown();
  if (!m) return null;
  const perp = kind === "perp";
  const rule =
    m.marginRule === "normal" ? t("Cross und Isolated") : m.marginRule === "noCross" ? t("Nur Isolated") : t("Nur Isolated, strikt");
  const tiers = m.marginTiers.length > 1 ? m.marginTiers : [];

  return (
    <div className="flex flex-col gap-4 p-3">
      <div className="flex items-center justify-between gap-2">
        <span className="flex items-center gap-1.5 text-data text-primary">
          <FileText size={13} strokeWidth={1.75} className="text-accent" />
          {perp ? t("Kontraktdetails") : t("Marktdetails")}
        </span>
        <span className="truncate text-label text-muted">{m.display}</span>
      </div>

      <Section title={t("Handel")}>
        {perp && <Row label={t("Max. Hebel")} value={m.maxLeverage ? `${m.maxLeverage}x` : "–"} />}
        {perp && <Row label={t("Margin-Modus")} value={rule} />}
        <Row label={t("Tick-Größe")} value={tick ? `${tick} ${m.quote}` : "–"} />
        <Row label={t("Lot-Größe")} value={`${lot(m.szDecimals)} ${m.base}`} />
        <Row label={perp ? t("Margin-Währung") : t("Quote-Währung")} value={m.quote} />
        {m.dex && <Row label="Perp-DEX" value={m.dex} />}
      </Section>

      {perp && (
        <Section title="Funding">
          <Row label={t("Rate (1h)")} value={<span className={signClass(ctx?.fundingPct)}>{fmtPct(ctx?.fundingPct, 4)}</span>} />
          <Row label={t("Nächste Zahlung")} value={countdown} />
          <Row label={t("Open Interest")} value={`${fmtCompact(ctx?.openInterest)} ${m.base}`} />
          <Row label={t("Open Interest (USD)")} value={fmtCompact(ctx?.oiUsd, "$")} />
        </Section>
      )}

      <Section title={t("24 Stunden")}>
        <Row label={t("Volumen ({coin})", { coin: m.base })} value={fmtCompact(ctx?.dayBaseVlm)} />
        <Row label={t("Volumen (USD)")} value={fmtCompact(ctx?.dayNtlVlm, "$")} />
        <Row label={t("Vortagespreis")} value={fmtNum(ctx?.prevDayPx)} />
        {!perp && ctx?.circulatingSupply && <Row label={t("Umlaufmenge")} value={fmtCompact(ctx.circulatingSupply)} />}
      </Section>

      <Section title={t("Deine Gebühren")}>
        {fees ? (
          <>
            <Row label="Taker" value={rate(perp ? fees.taker : fees.spotTaker)} />
            <Row label="Maker" value={rate(perp ? fees.maker : fees.spotMaker)} />
            <Row label={t("Volumen 14 Tage")} value={fmtCompact(fees.volume14d, "$")} />
          </>
        ) : (
          <span className="text-label text-muted">{t("Nach dem Verbinden siehst du hier deine Stufe.")}</span>
        )}
      </Section>

      {perp && tiers.length > 0 && (
        <Section title={t("Margin-Stufen")}>
          <div className="flex flex-col overflow-hidden rounded-control border border-hairline">
            <div className="flex justify-between bg-elevated px-2 py-1 text-label text-muted">
              <span>{t("Positionswert ab")}</span>
              <span>{t("Max. Hebel")}</span>
            </div>
            {tiers.map((x) => (
              <div key={x.lowerBound} className="flex justify-between px-2 py-1 text-data tnum hairline-t">
                <span className="text-secondary">{fmtCompact(x.lowerBound, "$")}</span>
                <span className="text-primary">{x.maxLeverage}x</span>
              </div>
            ))}
          </div>
        </Section>
      )}
    </div>
  );
}
