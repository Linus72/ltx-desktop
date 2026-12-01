import { useEffect, useState } from "react";
import { Zap } from "lucide-react";
import { useConnection } from "../stores/connection";
import { fmtCore, useLatency } from "../stores/latency";
import { locale, t } from "../lib/i18n";

function Clock() {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const id = setInterval(() => setNow(new Date()), 1000);
    return () => clearInterval(id);
  }, []);
  const opts: Intl.DateTimeFormatOptions = { hour: "2-digit", minute: "2-digit", second: "2-digit", hour12: false };
  return (
    <span className="flex items-center gap-2 tnum text-muted">
      <span title={t("Ortszeit")}>{now.toLocaleTimeString(locale(), opts)}</span>
      <span className="text-secondary">{now.toLocaleTimeString(locale(), { ...opts, timeZone: "UTC" })} UTC</span>
    </span>
  );
}

export function StatusBar() {
  const { status, latencyMs, network, stale } = useConnection();
  const last = useLatency((x) => x.last);
  const dot =
    status === "connected" && !stale ? "bg-long" : status === "connecting" || stale ? "bg-warning" : "bg-short";
  const label =
    status === "connected" ? (stale ? t("Daten veraltet") : t("Verbunden")) : status === "connecting" ? t("Verbinde…") : t("Getrennt");
  return (
    <footer className="flex h-6 shrink-0 items-center gap-3 bg-panel px-3 text-label text-secondary hairline-t">
      <span className="flex items-center gap-1.5">
        <span className="relative flex size-1.5">
          {status === "connected" && !stale && <span className={`absolute inset-0 animate-ping rounded-full ${dot} opacity-60`} />}
          <span className={`relative size-1.5 rounded-full ${dot}`} />
        </span>
        <span className={stale ? "text-warning" : undefined}>{label}</span>
      </span>
      <span className="tnum">{latencyMs != null ? `${latencyMs} ms` : "– ms"}</span>
      <span className={network === "mainnet" ? "text-warning" : "text-info"}>
        {network === "mainnet" ? "Mainnet" : "Testnet"}
      </span>
      <span className="flex-1" />
      {last && (
        <span
          className="flex items-center gap-1.5 tnum"
          title={t("Letzte Order: {total} ms gesamt, davon Börse {exchange} ms und Core {core} (Vorschau, Risiko, Signatur). Transport: {transport}.", {
            total: last.totalMs,
            exchange: last.exchangeMs,
            core: fmtCore(last.coreUs),
            transport: last.viaWs ? "WebSocket" : "HTTPS",
          })}
        >
          <Zap size={11} strokeWidth={2} className="text-accent" />
          <span className="text-primary">{last.totalMs} ms</span>
          <span className="text-muted">Core {fmtCore(last.coreUs)}</span>
          <span className="text-muted">{last.viaWs ? "WS" : "HTTPS"}</span>
        </span>
      )}
      <Clock />
      <span className="tnum text-muted">v{__APP_VERSION__}</span>
    </footer>
  );
}
