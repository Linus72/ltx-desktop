import { useEffect, useState } from "react";
import { Lock, ShieldCheck, TriangleAlert } from "lucide-react";
import type { RiskStatus } from "../../bindings";
import { ipc } from "../../lib/ipc";
import { fmtNum } from "../../lib/format";
import { useNav } from "../../stores/nav";
import { clock, remaining, useRisk } from "../../stores/risk";
import { Checkbox } from "../ui";
import { t } from "../../lib/i18n";

function useNow(ms = 1000) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), ms);
    return () => clearInterval(t);
  }, [ms]);
  return now;
}

export function LockCard({ status, large = false }: { status: RiskStatus; large?: boolean }) {
  const now = useNow();
  const l = status.lock && status.lock.until > now ? status.lock : null;
  if (l) {
    return (
      <div className="flex flex-col gap-1 rounded-panel border border-short/50 bg-short/10 p-3 text-short">
        <span className={`flex items-center gap-2 font-semibold ${large ? "text-nav" : "text-data"}`}>
          <Lock size={large ? 16 : 14} /> {t("Gesperrt, noch {time}", { time: remaining(l.until, now) })}
        </span>
        <span className="text-label">
          {l.reason}. {t("Bis {time} Uhr ist nur Reduce-only erlaubt. Es gibt keinen Entsperr-Knopf.", { time: clock(l.until) })}
        </span>
      </div>
    );
  }
  return (
    <div className="flex items-center gap-2 rounded-panel border border-long/40 bg-long/10 px-3 py-2 text-data text-long">
      <ShieldCheck size={14} /> {t("Handel frei")}{status.inHours ? "" : ` · ${t("außerhalb der Handelszeiten")}`}
    </div>
  );
}

function Bar({ used, limit }: { used: number; limit: number }) {
  const pct = limit > 0 ? Math.min(100, (used / limit) * 100) : 0;
  const tone = pct >= 100 ? "bg-short" : pct >= 70 ? "bg-warning" : "bg-long";
  return (
    <div className="h-1.5 w-full overflow-hidden rounded-full bg-elevated">
      <div className={`h-full ${tone}`} style={{ width: `${pct}%` }} />
    </div>
  );
}

export function DayMeters({ status }: { status: RiskStatus }) {
  const unit = status.lossUnit;
  return (
    <div className="flex flex-col gap-2 text-data">
      <div className="flex flex-col gap-1">
        <div className="flex justify-between">
          <span className="text-secondary">{t("Tageslimit")}</span>
          <span className="tnum text-primary">
            {fmtNum(status.lossUsed, 2)} / {status.lossLimit ? `${fmtNum(status.lossLimit)} ${unit}` : t("aus")}
          </span>
        </div>
        {status.lossLimit && <Bar used={Number(status.lossUsed)} limit={Number(status.lossLimit)} />}
        <span className="text-label text-muted">
          {t("Verlust heute plus offenes Risiko ({usd} USD bis zu den Stops)", { usd: fmtNum(status.openRiskUsd, 2) })}
        </span>
      </div>
      <div className="flex justify-between">
        <span className="text-secondary">{t("Trades heute")}</span>
        <span className="tnum text-primary">
          {status.tradesToday}
          {status.maxTrades != null ? ` / ${status.maxTrades}` : ""}
        </span>
      </div>
      <div className="flex justify-between">
        <span className="text-secondary">{t("Verlustserie")}</span>
        <span className={`tnum ${status.lossStreak > 0 ? "text-warning" : "text-primary"}`}>
          {status.lossStreak}
          {status.streakMax != null ? ` / ${status.streakMax}` : ""}
        </span>
      </div>
      <div className="flex justify-between">
        <span className="text-secondary">{t("Ergebnis heute")}</span>
        <span className={`tnum ${Number(status.realizedUsd) < 0 ? "text-short" : Number(status.realizedUsd) > 0 ? "text-long" : "text-primary"}`}>
          {fmtNum(status.realizedUsd, 2)} USD{status.realizedR ? ` · ${fmtNum(status.realizedR, 2)} R` : ""}
        </span>
      </div>
      {status.notes.map((n) => (
        <span key={n} className="flex items-start gap-1.5 text-label text-warning">
          <TriangleAlert size={12} className="mt-0.5 shrink-0" /> {n}
        </span>
      ))}
    </div>
  );
}

export function RiskGuardCard() {
  const status = useRisk((s) => s.status);
  const go = useNav((s) => s.go);
  if (!status) return null;
  return (
    <div className="flex flex-col gap-3 p-3">
      <div className="flex items-center justify-between">
        <span className="flex items-center gap-1.5 text-data font-semibold text-primary">
          <ShieldCheck size={14} className="text-accent" /> {t("Risiko-Wächter")}
        </span>
        <button className="text-label text-secondary hover:text-primary" onClick={() => go("risiko")}>
          Details
        </button>
      </div>
      <LockCard status={status} />
      <DayMeters status={status} />
    </div>
  );
}

export function ChecklistGate() {
  const status = useRisk((s) => s.status);
  if (!status?.rules.checklistOn || status.checklist.length === 0) return null;
  const toggle = (i: number, v: boolean) => {
    const next = status.checklist.map((c, j) => (j === i ? v : c.checked));
    void ipc.riskSetChecklist(next).then((s) => useRisk.setState({ status: s }));
  };
  return (
    <div className={`flex flex-col gap-1.5 rounded-control border p-2 ${status.checklistReady ? "border-long/40" : "border-warning/50"}`}>
      <span className={`text-label font-semibold ${status.checklistReady ? "text-long" : "text-warning"}`}>
        {status.checklistReady ? t("Checkliste erledigt") : t("Checkliste vor dem Trade")}
      </span>
      {status.checklist.map((c, i) => (
        <Checkbox key={c.text} checked={c.checked} onChange={(v) => toggle(i, v)} label={c.text} />
      ))}
    </div>
  );
}
