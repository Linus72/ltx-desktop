import { useEffect, useState } from "react";
import { CloudOff, RotateCw, ShieldAlert, WifiOff } from "lucide-react";
import { useConnection } from "../stores/connection";
import { ipc } from "../lib/ipc";
import { t } from "../lib/i18n";

function useOnline() {
  const [online, setOnline] = useState(() => navigator.onLine);
  useEffect(() => {
    const up = () => {
      setOnline(true);
      void ipc.reconnect();
    };
    const down = () => setOnline(false);
    window.addEventListener("online", up);
    window.addEventListener("offline", down);
    return () => {
      window.removeEventListener("online", up);
      window.removeEventListener("offline", down);
    };
  }, []);
  return online;
}

export function ConnectionBanner() {
  const status = useConnection((s) => s.status);
  const issue = useConnection((s) => s.issue);
  const online = useOnline();
  if (status === "connected" || (online && !issue)) return null;

  const [Icon, title, body] = !online
    ? [WifiOff, t("Keine Internetverbindung"), t("Dein Mac ist offline. LTX verbindet sich automatisch, sobald das Netz zurück ist.")]
    : issue === "dns"
      ? [
          ShieldAlert,
          t("Dieses Netzwerk sperrt Hyperliquid"),
          t("Dein Mac ist online, aber der DNS-Server dieses Netzwerks gibt die Adresse von Hyperliquid nicht heraus. Firmen-, Schul- und Uni-Netze sperren Krypto-Börsen oft so. Wechsle das Netz, zum Beispiel auf einen Handy-Hotspot. LTX verbindet sich dann von selbst."),
        ]
      : [
          CloudOff,
          t("Hyperliquid ist nicht erreichbar"),
          t("Die Adresse wird gefunden, aber die Verbindung kommt nicht zustande. Eine Firewall oder ein Proxy kann sie blockieren, oder Hyperliquid hat gerade eine Störung. LTX versucht es weiter."),
        ];
  const busy = status === "connecting";

  return (
    <div role="alert" className="flex shrink-0 items-center gap-3 border-b border-warning/40 bg-warning/10 px-3 py-2 text-warning">
      <Icon size={16} strokeWidth={1.75} className="shrink-0" />
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="text-data font-medium">{title}</span>
        <span className="text-label text-secondary">{body}</span>
      </div>
      {online && (
        <button
          onClick={() => void ipc.reconnect()}
          disabled={busy}
          className="flex h-7 shrink-0 items-center gap-1.5 rounded-control border border-warning/50 px-3 text-label font-medium hover:bg-warning/10 disabled:opacity-60"
        >
          <RotateCw size={12} strokeWidth={2} className={busy ? "animate-spin" : undefined} />
          {busy ? t("Verbinde…") : t("Erneut versuchen")}
        </button>
      )}
    </div>
  );
}
