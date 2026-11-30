import { useState } from "react";
import { Bell, OctagonX, Timer } from "lucide-react";
import { ipc } from "../../lib/ipc";
import { act } from "../../lib/actions";
import { t } from "../../lib/i18n";
import { useAccount } from "../../stores/account";
import { useSettings } from "../../stores/settings";
import { useMarkets } from "../../stores/markets";
import { useNotices } from "../../stores/notices";
import { Button, Dialog, NumberInput } from "../ui";
import { LayoutMenu } from "./LayoutMenu";

export function ProTools({ marketId }: { marketId: string }) {
  const canTrade = useAccount((s) => Boolean(s.snap.active?.canTrade));
  const nOrders = useAccount((s) => s.snap.openOrders.length);
  const nPositions = useAccount((s) => s.snap.positions.length);
  const dead = useSettings((s) => s.s?.deadManSecs ?? null);
  const mark = useMarkets((s) => s.ctxs[marketId]?.markPx ?? "");
  const name = useMarkets((s) => s.byId[marketId]?.display ?? marketId);
  const [kill, setKill] = useState(false);
  const [alert, setAlert] = useState(false);
  const [dm, setDm] = useState(false);
  const [price, setPrice] = useState("");
  const [note, setNote] = useState("");
  const [secs, setSecs] = useState(String(dead ?? 60));

  return (
    <div className="ml-auto flex items-center gap-1 pr-1">
      <LayoutMenu />
      <Button
        variant="ghost"
        className="h-7"
        title={t("Preisalarm")}
        aria-label={t("Preisalarm anlegen")}
        onClick={() => {
          setPrice(mark ?? "");
          setAlert(true);
        }}
      >
        <Bell size={16} strokeWidth={1.75} />
      </Button>
      <Button
        variant="ghost"
        className={`h-7 ${dead ? "text-warning" : ""}`}
        title={dead ? t("Dead-Man-Switch aktiv ({dead} s)", { dead }) : t("Dead-Man-Switch")}
        aria-label={t("Dead-Man-Switch")}
        disabled={!canTrade}
        onClick={() => setDm(true)}
      >
        <Timer size={16} strokeWidth={1.75} />
        {dead ? <span className="text-label tnum">{dead}s</span> : null}
      </Button>
      <Button
        variant="outline"
        className="h-7 border-short text-short"
        disabled={!canTrade}
        title={t("Kill-Switch: alle Orders stornieren und alle Positionen schließen")}
        onClick={() => setKill(true)}
      >
        <OctagonX size={16} strokeWidth={1.75} /> Kill
      </Button>
      {kill && (
        <Dialog title={t("Kill-Switch")} onClose={() => setKill(false)}>
          <p className="text-data text-secondary">
            {t("Storniert alle {nOrders} offenen Orders und schließt alle {nPositions} Positionen per Market-Order.", { nOrders, nPositions })}
          </p>
          <Button
            variant="short"
            autoFocus
            onClick={() => {
              setKill(false);
              void act(t("Kill-Switch"), () => ipc.killSwitch());
            }}
          >
            {t("Alles schließen")}
          </Button>
        </Dialog>
      )}
      {dm && (
        <Dialog title={t("Dead-Man-Switch")} onClose={() => setDm(false)}>
          <p className="text-data text-secondary">
            {t("LTX erneuert laufend eine geplante Stornierung. Bricht die App oder Verbindung ab, storniert Hyperliquid nach Ablauf alle offenen Orders. Höchstens 10 Auslösungen pro Tag.")}
          </p>
          <NumberInput label={t("Sekunden")} value={secs} onChange={setSecs} />
          <div className="grid grid-cols-2 gap-2">
            <Button
              variant="outline"
              onClick={async () => {
                setDm(false);
                const s = await ipc.setDeadMan(null).catch(() => null);
                if (s) useSettings.setState({ s });
              }}
            >
              {t("Ausschalten")}
            </Button>
            <Button
              variant="primary"
              onClick={async () => {
                setDm(false);
                const s = await ipc.setDeadMan(Math.max(10, Number(secs) || 60)).catch(() => null);
                if (s) useSettings.setState({ s });
              }}
            >
              {t("Aktivieren")}
            </Button>
          </div>
        </Dialog>
      )}
      {alert && (
        <Dialog title={t("Preisalarm · {name}", { name })} onClose={() => setAlert(false)}>
          <NumberInput label={t("Preis")} value={price} onChange={setPrice} />
          <input
            value={note}
            onChange={(e) => setNote(e.target.value)}
            placeholder={t("Notiz (optional)")}
            className="h-input rounded-control border border-hairline bg-elevated px-2 text-input outline-none focus:border-accent"
          />
          <Button
            variant="primary"
            onClick={async () => {
              try {
                await ipc.addAlert(marketId, price, note);
                useNotices.getState().push({ level: "success", title: t("Preisalarm"), body: t("{name} bei {price}", { name, price }) });
                setAlert(false);
              } catch (e) {
                useNotices.getState().push({ level: "error", title: t("Preisalarm"), body: String(e) });
              }
            }}
          >
            {t("Anlegen")}
          </Button>
        </Dialog>
      )}
    </div>
  );
}
