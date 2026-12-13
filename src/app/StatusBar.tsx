import { useEffect, useState } from "react";
import { Coffee, Download, RotateCw, ShieldAlert, ShieldCheck, Zap } from "lucide-react";
import { useConnection } from "../stores/connection";
import { fmtCore, useLatency } from "../stores/latency";
import { locale, t } from "../lib/i18n";
import { ipc } from "../lib/ipc";
import { useUpdate } from "../stores/update";
import { usePro } from "../stores/pro";
import { act } from "../lib/actions";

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

function UpdateChip() {
  const st = useUpdate((x) => x.status);
  if (st.state === "downloading") {
    return (
      <span className="flex items-center gap-1.5 tnum text-muted">
        <Download size={11} strokeWidth={2} className="text-accent" />
        {t("Update {version}", { version: st.version })}
        {st.progress != null && <span>{st.progress}%</span>}
      </span>
    );
  }
  if (st.state !== "ready") return null;
  return (
    <button
      onClick={() => void ipc.restartApp()}
      title={t("LTX neu starten, um Version {version} zu nutzen. Offene Orders und Positionen bleiben auf der Börse.", { version: st.version })}
      className="flex h-4.5 items-center gap-1.5 rounded-full bg-accent px-2 font-medium text-accent-on hover:opacity-90"
    >
      <RotateCw size={10} strokeWidth={2.25} />
      {t("Update {version} · Neu starten", { version: st.version })}
    </button>
  );
}

function Protection() {
  const s = usePro((x) => x.s);
  if (!s || s.protection.length === 0) return null;
  const stealth = s.plans.filter((p) => p.mode === "stealth" && p.state === "active").length;
  const open = s.protection.filter((r) => !r.protected);
  return (
    <>
      {open.length > 0 ? (
        <span className="flex items-center gap-1 text-short" title={open.map((r) => `${r.coin}: ${r.reason}`).join("\n")}>
          <ShieldAlert size={11} strokeWidth={2} />
          {t("Ungeschützt: {count}", { count: open.length })}
        </span>
      ) : (
        <span className="flex items-center gap-1 text-long" title={s.protection.map((r) => `${r.coin}: ${r.reason}`).join("\n")}>
          <ShieldCheck size={11} strokeWidth={2} />
          {t("Geschützt {count}/{total}", { count: s.protection.length, total: s.protection.length })}
        </span>
      )}
      {stealth > 0 && (
        <button
          className="text-accent hover:underline"
          title={t("Alle Stealth-Stops als echte Stops an die Börse legen")}
          onClick={() => void act(t("Stops an die Börse"), () => ipc.proMaterialize(null))}
        >
          {t("Stealth {count} · an die Börse", { count: stealth })}
        </button>
      )}
      {s.wsDownSince != null && stealth > 0 && <span className="text-warning">{t("Stealth prüft per REST")}</span>}
      {s.awake && (
        <span
          className="flex items-center gap-1 text-muted"
          title={t(
            "Der Mac bleibt wach, solange Positionen oder Pläne offen sind. Ein zugeklapptes MacBook schläft in der Regel trotzdem, dann schützt der Notfall-Stop an der Börse.",
          )}
        >
          <Coffee size={11} strokeWidth={2} />
          {t("Wach")}
        </span>
      )}
    </>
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
    <footer className="ltx-bar flex h-6 shrink-0 items-center gap-3 bg-panel px-3 text-label text-secondary hairline-t">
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
      <Protection />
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
      <UpdateChip />
      <Clock />
      <span className="tnum text-muted">v{__APP_VERSION__} Beta</span>
    </footer>
  );
}
