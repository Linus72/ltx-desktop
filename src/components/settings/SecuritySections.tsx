import { useEffect, useState } from "react";
import { Fingerprint, Lock, Send } from "lucide-react";
import type { RemoteSettings, SecuritySettings, TelegramStatus } from "../../bindings";
import { errorText, ipc } from "../../lib/ipc";
import { locale, t } from "../../lib/i18n";
import { useSettings } from "../../stores/settings";
import { useNotices } from "../../stores/notices";
import { Button, NumberInput } from "../ui";
import { SettingCard, SettingRow, Toggle } from "./kit";

const ok = (title: string, body: string) => useNotices.getState().push({ level: "success", title, body });
const fail = (title: string, e: unknown) => useNotices.getState().push({ level: "error", title, body: errorText(e) });

const COMMANDS: [string, string][] = [
  ["/status", "Konto, Ergebnis des Tages, Sperren"],
  ["/positionen", "Offene Positionen mit Stop und Liquidation"],
  ["/orders", "Offene Orders"],
  ["/flat", "Alle Positionen reduce-only schließen und Algos pausieren, Bestätigung mit /flat ok innerhalb von 60 s"],
  ["/cancel", "Alle Orders löschen"],
  ["/sperren", "Handel bis Ende des Handelstags sperren"],
  ["/hilfe", "Liste der Befehle"],
];

const ALARMS: { key: keyof RemoteSettings; title: string; description: string }[] = [
  { key: "alarmStop", title: "Stop ausgelöst", description: "Börsen-Stop oder Stealth-Stop hat eine Position geschlossen." },
  { key: "alarmEmergency", title: "Notfall-Stop ausgelöst", description: "Der weite Stop an der Börse hat gegriffen." },
  { key: "alarmDisconnect", title: "Verbindung weg", description: "Nur bei offener Position." },
  { key: "alarmScreener", title: "Screener-Treffer", description: "Filter mit eingeschaltetem Alarm hat einen neuen Markt." },
  { key: "alarmDailyLimit", title: "Tageslimit erreicht", description: "Die Risiko-Engine sperrt bis zum nächsten Handelstag." },
];

function useTelegramStatus() {
  const [st, setSt] = useState<TelegramStatus | null>(null);
  useEffect(() => {
    let alive = true;
    const load = () =>
      void ipc
        .telegramStatus()
        .then((s) => alive && setSt(s))
        .catch(() => undefined);
    load();
    const t = window.setInterval(load, 3000);
    return () => {
      alive = false;
      window.clearInterval(t);
    };
  }, []);
  return [st, setSt] as const;
}

function stateText(st: TelegramStatus, r: RemoteSettings) {
  if (!st.hasToken) return t("Kein Token hinterlegt");
  if (!r.telegram) return t("Aus");
  if (st.lastError) return st.lastError;
  if (!r.chatId) return t("Wartet auf eine Nachricht an den Bot");
  if (st.polling) return st.lastOk ? t("Verbunden, zuletzt {time}", { time: new Date(st.lastOk).toLocaleTimeString(locale()) }) : t("Verbindet");
  return t("Startet");
}

export function RemoteSection() {
  const s = useSettings((x) => x.s);
  const save = useSettings((x) => x.save);
  const [st, setSt] = useTelegramStatus();
  const [chat, setChat] = useState(s?.remote.chatId != null ? String(s.remote.chatId) : "");
  const [busy, setBusy] = useState(false);
  if (!s) return null;
  const r = s.remote;
  const put = (patch: Partial<RemoteSettings>, title = t("Fernbedienung")) =>
    save({ remote: { ...r, ...patch } }).then(
      () => ok(title, t("Gespeichert")),
      (e) => fail(title, e),
    );
  const chatValid = /^-?\d{1,16}$/.test(chat.trim());
  const chatDirty = chat.trim() !== (r.chatId != null ? String(r.chatId) : "");
  const foreign = st?.foreignChatId != null && st.foreignChatId !== r.chatId ? st : null;
  const run = (fn: () => Promise<unknown>) => {
    setBusy(true);
    void fn().finally(() => setBusy(false));
  };
  return (
    <>
      <SettingCard title={t("Telegram-Bot")}>
        <SettingRow
          title={t("Bot-Token")}
          description={t("Token von @BotFather kopieren und hier aus der Zwischenablage übernehmen. Er liegt nur im Schlüsselbund, die Zwischenablage wird danach geleert.")}
        >
          {st?.hasToken && <span className="text-data text-secondary">{st.botName ?? t("hinterlegt")}</span>}
          <Button
            disabled={busy}
            onClick={() =>
              run(() =>
                ipc.telegramSetToken().then(
                  (n) => {
                    setSt(n);
                    ok("Telegram", n.botName ? t("Token gespeichert für {name}", { name: n.botName }) : t("Token gespeichert"));
                  },
                  (e) => fail("Telegram", e),
                ),
              )
            }
          >
            {t("Aus Zwischenablage")}
          </Button>
          {st?.hasToken && (
            <Button
              variant="ghost"
              disabled={busy}
              onClick={() =>
                run(() =>
                  ipc.telegramDeleteToken().then(
                    (n) => {
                      setSt(n);
                      ok("Telegram", t("Token gelöscht"));
                    },
                    (e) => fail("Telegram", e),
                  ),
                )
              }
            >
              {t("Löschen")}
            </Button>
          )}
        </SettingRow>
        <SettingRow title={t("Fernbedienung aktiv")} description={st ? stateText(st, r) : undefined} warn={!!st?.lastError && r.telegram}>
          <Toggle checked={r.telegram} disabled={!st?.hasToken && !r.telegram} onChange={(v) => void put({ telegram: v })} label={t("Fernbedienung aktiv")} />
        </SettingRow>
        <SettingRow
          title={t("Freigegebener Chat")}
          description={t("Nur dieser Chat darf Befehle senden und bekommt Alarme. Nachrichten anderer Chats werden ignoriert.")}
        >
          <div className="flex h-input w-44 items-center rounded-control border border-hairline bg-elevated px-2 focus-within:border-accent">
            <input
              value={chat}
              placeholder={t("Chat-ID")}
              inputMode="numeric"
              onChange={(e) => setChat(e.target.value.replace(/[^\d-]/g, ""))}
              className="min-w-0 flex-1 bg-transparent text-right text-input tnum outline-none placeholder:text-muted"
            />
          </div>
          <Button
            variant="primary"
            disabled={!chatDirty || (chat.trim() !== "" && !chatValid)}
            onClick={() => void put({ chatId: chat.trim() === "" ? null : Number(chat.trim()) }, t("Chat-ID"))}
          >
            {t("Speichern")}
          </Button>
        </SettingRow>
        {foreign && (
          <SettingRow
            title={t("Unbekannter Chat hat geschrieben")}
            description={t("{name} · {id}. Nur übernehmen, wenn das dein eigener Chat ist.", { name: foreign.foreignChatName || t("Ohne Namen"), id: String(foreign.foreignChatId) })}
            warn
          >
            <Button
              onClick={() => {
                setChat(String(foreign.foreignChatId));
                void put({ chatId: foreign.foreignChatId }, t("Chat-ID"));
              }}
            >
              {t("Übernehmen")}
            </Button>
          </SettingRow>
        )}
        <SettingRow title={t("Testnachricht")} description={t("Prüft Token, Chat-ID und Verbindung.")}>
          <Button
            disabled={busy || !st?.hasToken || !r.telegram || r.chatId == null}
            onClick={() => run(() => ipc.telegramTest().then(() => ok("Telegram", t("Testnachricht unterwegs")), (e) => fail("Telegram", e)))}
          >
            <Send size={13} /> {t("Senden")}
          </Button>
        </SettingRow>
      </SettingCard>
      <SettingCard title={t("Alarme aufs Handy")}>
        {ALARMS.map((a) => (
          <SettingRow key={a.key} title={t(a.title)} description={t(a.description)}>
            <Toggle checked={Boolean(r[a.key])} onChange={(v) => void put({ [a.key]: v } as Partial<RemoteSettings>)} label={t(a.title)} />
          </SettingRow>
        ))}
      </SettingCard>
      <SettingCard
        title={t("Befehle")}
        footer={<span className="text-label text-muted">{t("Positionen eröffnen, Limits ändern oder Sperren aufheben geht nur in der App.")}</span>}
      >
        {COMMANDS.map(([cmd, text]) => (
          <SettingRow key={cmd} title={cmd} description={t(text)} />
        ))}
      </SettingCard>
    </>
  );
}

export function SecuritySection() {
  const s = useSettings((x) => x.s);
  const save = useSettings((x) => x.save);
  const [above, setAbove] = useState(s?.security.touchIdAboveUsd ?? "1000");
  const [mins, setMins] = useState(String(s?.security.lockMinutes ?? 15));
  if (!s) return null;
  const sec = s.security;
  const dirty = above !== sec.touchIdAboveUsd || mins !== String(sec.lockMinutes);
  const next: SecuritySettings = { touchIdAboveUsd: above || "0", lockMinutes: Math.max(0, Math.min(1440, Math.round(Number(mins) || 0))) };
  return (
    <>
      <SettingCard
        title="Touch ID"
        footer={
          <div className="flex items-center justify-between gap-4">
            <span className="text-label text-muted">{t("Änderungen hier verlangen selbst Touch ID oder das Gerätepasswort.")}</span>
            <Button
              variant="primary"
              disabled={!dirty}
              onClick={() =>
                void save({ security: next }).then(
                  () => {
                    setMins(String(next.lockMinutes));
                    ok(t("Sicherheit||security"), t("Gespeichert"));
                  },
                  (e) => fail(t("Sicherheit||security"), e),
                )
              }
            >
              {t("Speichern")}
            </Button>
          </div>
        }
      >
        <SettingRow title={t("Grenze für Mainnet-Orders")} description={t("Neue Mainnet-Orders mit größerem Nominalwert brauchen Touch ID. Reduce-only ist ausgenommen.")}>
          <NumberInput className="w-36" value={above} onChange={setAbove} suffix="USD" />
        </SettingRow>
        <SettingRow title={t("App sperren nach")} description={t("Minuten ohne Eingabe, 0 schaltet die Sperre aus. Stops, Automationen, Algos und Telegram laufen weiter.")}>
          <NumberInput className="w-36" value={mins} onChange={setMins} suffix="min" />
        </SettingRow>
      </SettingCard>
      <SettingCard title={t("Immer mit Touch ID")}>
        <SettingRow title={t("Risiko-Limits und Regeln")} description={t("Jede Änderung, auch Lockerungen mit Wartezeit.")} />
        <SettingRow title={t("Wechsel auf Mainnet")} description={t("Freischalten und Umschalten.")} />
        <SettingRow title={t("Schlüssel")} description={t("Konten mit Agent hinzufügen oder löschen, Telegram-Token hinterlegen oder löschen.")} />
        <SettingRow title={t("Freigegebener Telegram-Chat")} description={t("Chat-ID ändern oder Fernbedienung einschalten.")} />
      </SettingCard>
      <SettingCard title={t("Sofort sperren")}>
        <SettingRow title={t("Oberfläche sperren")} description={t("Entsperren mit Touch ID oder dem Gerätepasswort.")}>
          <Button onClick={() => void ipc.appLockNow().catch((e) => fail(t("Sperre"), e))}>
            <Lock size={13} /> {t("Jetzt sperren")}
          </Button>
        </SettingRow>
      </SettingCard>
    </>
  );
}

export function LockScreen() {
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const unlock = () => {
    setBusy(true);
    setErr(null);
    void ipc
      .appUnlock()
      .catch((e) => setErr(errorText(e)))
      .finally(() => setBusy(false));
  };
  return (
    <div className="fixed inset-0 z-[200] flex items-center justify-center bg-base/95 backdrop-blur-sm fade-in" role="dialog" aria-modal="true" aria-label={t("LTX gesperrt")}>
      <div className="flex w-80 flex-col items-center gap-4 rounded-panel border border-hairline bg-panel px-6 py-7 text-center">
        <span className="flex size-12 items-center justify-center rounded-panel bg-elevated text-accent">
          <Lock size={22} strokeWidth={1.75} />
        </span>
        <div className="flex flex-col gap-1">
          <h2 className="text-[18px] font-semibold text-primary">{t("LTX ist gesperrt")}</h2>
          <p className="text-data leading-5 text-secondary">{t("Stops, Automationen, Algos und Telegram laufen weiter.")}</p>
        </div>
        <Button variant="primary" className="w-full" disabled={busy} autoFocus onClick={unlock}>
          <Fingerprint size={14} /> {busy ? t("Warte auf Touch ID") : t("Mit Touch ID entsperren")}
        </Button>
        {err && <p className="text-label text-short">{err}</p>}
      </div>
    </div>
  );
}
