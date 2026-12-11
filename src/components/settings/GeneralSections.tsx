import { useState } from "react";
import { Compass, Lock, RotateCcw, RotateCw, Sparkles, Trash2, RefreshCw, TriangleAlert } from "lucide-react";
import { errorText, ipc } from "../../lib/ipc";
import { locale, t } from "../../lib/i18n";
import { useSettings } from "../../stores/settings";
import { PRESETS, useLayout } from "../../stores/layout";
import { useNotices } from "../../stores/notices";
import { useUpdate } from "../../stores/update";
import { useConnection } from "../../stores/connection";
import { fmtCore, useLatency } from "../../stores/latency";
import { Button, Checkbox, Dialog, NumberInput, Segmented } from "../ui";
import { LogoFull } from "../Logo";
import { LanguagePicker } from "../LanguagePicker";
import { ThemePicker } from "./ThemePicker";
import { useOnboarding } from "../../app/Onboarding";
import { useTour } from "../../app/Tour";
import { SettingCard, SettingRow, StatTile, Toggle } from "./kit";

const ok = (title: string, body: string) => useNotices.getState().push({ level: "success", title, body });
const fail = (title: string, e: unknown) => useNotices.getState().push({ level: "error", title, body: errorText(e) });

function MainnetCard() {
  const s = useSettings((x) => x.s);
  const setMainnet = useSettings((x) => x.setMainnet);
  const [open, setOpen] = useState(false);
  const [phrase, setPhrase] = useState("");
  const [ack, setAck] = useState(false);
  if (!s) return null;
  const close = () => {
    setOpen(false);
    setPhrase("");
    setAck(false);
  };
  return (
    <SettingCard title="Mainnet">
      <SettingRow
        title={s.mainnetUnlocked ? t("Freigeschaltet") : t("Gesperrt")}
        warn={s.mainnetUnlocked}
        description={
          s.mainnetUnlocked
            ? t("Orders auf Mainnet bewegen echtes Geld. Jede Order läuft vorher durch die Risikolimits.")
            : t("Solange gesperrt, signiert und sendet LTX nichts auf Mainnet.")
        }
      >
        {s.mainnetUnlocked ? (
          <Button variant="outline" onClick={() => void setMainnet(false).then(() => ok("Mainnet", t("Wieder gesperrt")), (e) => fail("Mainnet", e))}>
            <Lock size={13} /> {t("Wieder sperren")}
          </Button>
        ) : (
          <Button variant="outline" className="border-warning/60 text-warning" onClick={() => setOpen(true)}>
            <TriangleAlert size={13} /> {t("Mainnet freischalten…")}
          </Button>
        )}
      </SettingRow>
      {open && (
        <Dialog title={t("Mainnet freischalten")} onClose={close} width={440}>
          <div className="flex flex-col gap-3 text-data text-secondary">
            <div className="flex gap-2 rounded-control border border-warning/40 bg-warning/10 p-3 text-warning">
              <TriangleAlert size={16} className="mt-0.5 shrink-0" />
              <span>{t("Auf Mainnet handelst du mit echtem Geld. Verluste sind real und lassen sich nicht rückgängig machen.")}</span>
            </div>
            <span>{t("Diese Risikolimits gelten für jede Order und lassen sich unter Handel → Risikolimits ändern:")}</span>
            <div className="grid grid-cols-3 gap-2">
              <StatTile label={t("Max. Ordergröße")} value={`${s.risk.maxOrderUsd} USD`} />
              <StatTile label={t("Max. Hebel")} value={`${s.risk.maxLeverage}x`} />
              <StatTile label={t("Max. Abweichung")} value={`${s.risk.maxPriceDeviationPct} %`} />
            </div>
            <Checkbox checked={ack} onChange={setAck} label={t("Ich verstehe, dass Mainnet-Orders echtes Geld bewegen.")} />
            <label className="flex flex-col gap-1">
              <span className="text-label text-muted">{t("Zur Bestätigung MAINNET eintippen")}</span>
              <input
                value={phrase}
                onChange={(e) => setPhrase(e.target.value)}
                spellCheck={false}
                autoComplete="off"
                className="h-input rounded-control border border-hairline bg-base px-2 text-data tnum text-primary outline-none focus:border-warning"
              />
            </label>
            <div className="flex justify-end gap-2 pt-1">
              <Button variant="ghost" onClick={close}>
                {t("Abbrechen")}
              </Button>
              <Button
                variant="outline"
                className="border-warning text-warning"
                disabled={!ack || phrase.trim() !== "MAINNET"}
                onClick={() =>
                  void setMainnet(true, phrase).then(
                    () => {
                      close();
                      ok("Mainnet", t("Freigeschaltet. Oben unter Aktives Netz umschalten."));
                    },
                    (e) => fail("Mainnet", e),
                  )
                }
              >
                {t("Freischalten")}
              </Button>
            </div>
          </div>
        </Dialog>
      )}
    </SettingCard>
  );
}

export function NetworkSection() {
  const conn = useConnection();
  const last = useLatency((x) => x.last);
  const s = useSettings((x) => x.s);
  const save = useSettings((x) => x.save);
  if (!s) return null;
  return (
    <>
      <div className="mb-3 grid grid-cols-3 gap-3">
        <StatTile
          label={t("Verbindung")}
          value={conn.status === "connected" ? (conn.stale ? t("Veraltet") : t("Verbunden")) : conn.status === "connecting" ? t("Verbinde…") : t("Getrennt")}
          tone={conn.status === "connected" && !conn.stale ? "good" : conn.status === "disconnected" ? "bad" : "warn"}
        />
        <StatTile label={t("Latenz (WebSocket)")} value={conn.latencyMs != null ? `${conn.latencyMs} ms` : "–"} />
        <StatTile label="Reconnects" value={conn.reconnects} />
      </div>
      <div className="mb-4 grid grid-cols-3 gap-3">
        <StatTile label={t("Letzte Order gesamt")} value={last ? `${last.totalMs} ms` : "–"} tone={last ? "info" : undefined} />
        <StatTile label={t("Davon Core")} value={last ? fmtCore(last.coreUs) : "–"} />
        <StatTile label="Transport" value={last ? (last.viaWs ? "WebSocket" : "HTTPS") : "–"} />
      </div>
      <SettingCard title={t("Netz")}>
        <SettingRow
          title={t("Aktives Netz")}
          description={
            s.mainnetUnlocked
              ? t("Mainnet ist freigeschaltet. Beim Wechsel werden Verbindung, Märkte und Konto neu geladen.")
              : t("Mainnet ist gesperrt. Unten bewusst freischalten.")
          }
        >
          <Segmented
            className="w-52"
            value={s.network}
            onChange={(v) =>
              void save({ network: v }).then(
                () => ok(t("Netz"), v === "mainnet" ? t("Mainnet aktiv: echtes Geld") : t("Testnet aktiv")),
                (e) => fail(t("Netz"), e),
              )
            }
            options={[
              { id: "testnet", label: "Testnet" },
              { id: "mainnet", label: "Mainnet", disabled: !s.mainnetUnlocked },
            ]}
          />
        </SettingRow>
        <SettingRow
          title={t("DNS über HTTPS (Cloudflare)")}
          description={t(
            "Für Netze, die Hyperliquid per DNS sperren. Findet der normale DNS-Server die Adresse nicht, fragt LTX verschlüsselt bei Cloudflare (1.1.1.1) nach. Die Verbindung zu Hyperliquid bleibt verschlüsselt und wird wie immer über das Zertifikat geprüft. Cloudflare sieht nur, welche Adresse gesucht wird. Ob du eine Sperre umgehen darfst, regeln die Nutzungsbedingungen des Netzbetreibers.",
          )}
        >
          <Toggle checked={s.dnsOverHttps} onChange={(v) => void save({ dnsOverHttps: v })} label={t("DNS über HTTPS (Cloudflare)")} />
        </SettingRow>
        <SettingRow
          title={t("Erlaubte Verbindungen")}
          description={t(
            "api.hyperliquid.xyz, api.hyperliquid-testnet.xyz, das WalletConnect-Relay, für Ledger-Einzahlungen die offiziellen Arbitrum-RPCs, für Updates GitHub und für Phantom nur 127.0.0.1. Mit DNS über HTTPS zusätzlich 1.1.1.1 und 1.0.0.1.",
          )}
        />
      </SettingCard>
      <MainnetCard />
    </>
  );
}

export function TradingSection() {
  const s = useSettings((x) => x.s);
  const save = useSettings((x) => x.save);
  const [slip, setSlip] = useState(s?.slippagePct ?? "1");
  const [tape, setTape] = useState(s?.tapeMinUsd ?? "0");
  const [secs, setSecs] = useState(String(s?.deadManSecs ?? 60));
  if (!s) return null;
  return (
    <>
      <SettingCard title={t("Order-Eingabe")}>
        <SettingRow title={t("One-Click-Modus")} description={t("Orders ohne Bestätigungsdialog senden. Die Risiko-Prüfung läuft trotzdem immer.")} warn={s.oneClick}>
          <Toggle checked={s.oneClick} onChange={(v) => void save({ oneClick: v })} label={t("One-Click-Modus")} />
        </SettingRow>
        <SettingRow title={t("Slippage für Market-Orders")} description={t("Grenzpreis der IOC-Order relativ zum aktuellen Preis.")}>
          <NumberInput className="w-28" value={slip} onChange={setSlip} suffix="%" />
          <Button variant="outline" className="h-input" onClick={() => void save({ slippagePct: slip || "1" }).then(() => ok(t("Handel"), t("Slippage gespeichert")))}>
            {t("Speichern")}
          </Button>
        </SettingRow>
      </SettingCard>
      <SettingCard title={t("Marktdaten")}>
        <SettingRow title={t("Orderbuch-Tiefe")} description={t("Stufen je Seite, die der Core an die Oberfläche liefert.")}>
          <Segmented
            className="w-44"
            value={String(s.bookDepth)}
            onChange={(v) => void save({ bookDepth: Number(v) })}
            options={["10", "20", "50"].map((v) => ({ id: v, label: v }))}
          />
        </SettingRow>
        <SettingRow
          title={t("Bildrate")}
          description={t("Wie oft Orderbuch, Tape und Kerze neu gezeichnet werden. 60 fps wirkt flüssiger, 30 fps spart Akku.")}
        >
          <Segmented
            className="w-44"
            value={String(s.feedFps)}
            onChange={(v) => void save({ feedFps: Number(v) })}
            options={["30", "60"].map((v) => ({ id: v, label: `${v} fps` }))}
          />
        </SettingRow>
        <SettingRow title={t("Tape-Mindestgröße")} description={t("Kleinere Trades ausblenden. Das CVD zählt sie trotzdem.")}>
          <NumberInput className="w-32" value={tape} onChange={setTape} suffix="USD" />
          <Button variant="outline" className="h-input" onClick={() => void save({ tapeMinUsd: tape || "0" }).then(() => ok(t("Handel"), t("Tape-Filter gespeichert")))}>
            {t("Speichern")}
          </Button>
        </SettingRow>
      </SettingCard>
      <SettingCard title={t("Absicherung")}>
        <SettingRow
          title={t("Dead-Man-Switch")}
          description={t("LTX erneuert laufend eine geplante Stornierung. Bricht die Verbindung ab, storniert Hyperliquid alle offenen Orders nach Ablauf.")}
        >
          {s.deadManSecs != null && <NumberInput className="w-24" value={secs} onChange={setSecs} suffix="s" />}
          <Toggle
            checked={s.deadManSecs != null}
            label={t("Dead-Man-Switch")}
            onChange={(v) =>
              void ipc
                .setDeadMan(v ? Math.max(10, Number(secs) || 60) : null)
                .then((next) => useSettings.setState({ s: next }))
                .catch((e) => fail(t("Dead-Man-Switch"), e))
            }
          />
        </SettingRow>
      </SettingCard>
    </>
  );
}

export function RiskSection() {
  const s = useSettings((x) => x.s);
  const save = useSettings((x) => x.save);
  const [maxUsd, setMaxUsd] = useState(s?.risk.maxOrderUsd ?? "");
  const [maxLev, setMaxLev] = useState(String(s?.risk.maxLeverage ?? ""));
  const [dev, setDev] = useState(s?.risk.maxPriceDeviationPct ?? "");
  if (!s) return null;
  const dirty = maxUsd !== s.risk.maxOrderUsd || maxLev !== String(s.risk.maxLeverage) || dev !== s.risk.maxPriceDeviationPct;
  return (
    <SettingCard
      title={t("Grenzen je Order")}
      footer={
        <div className="flex items-center justify-between">
          <span className="text-label text-muted">{t("Gilt für jede Order, auch per Hotkey, One-Click und Chart.")}</span>
          <Button
            variant="primary"
            disabled={!dirty}
            onClick={() =>
              void save({ risk: { maxOrderUsd: maxUsd || "0", maxLeverage: Math.max(1, Number(maxLev) || 1), maxPriceDeviationPct: dev || "1" } }).then(
                () => ok(t("Risikolimits"), t("Gespeichert")),
                (e) => fail(t("Risikolimits"), e),
              )
            }
          >
            {t("Speichern")}
          </Button>
        </div>
      }
    >
      <SettingRow title={t("Maximale Ordergröße")} description={t("Summe der nicht reduzierenden Orders in USD. Schließen ist immer erlaubt.")}>
        <NumberInput className="w-36" value={maxUsd} onChange={setMaxUsd} suffix="USD" />
      </SettingRow>
      <SettingRow title={t("Maximaler Hebel")} description={t("Zusätzlich zum Maximum des Markts.")}>
        <NumberInput className="w-36" value={maxLev} onChange={setMaxLev} suffix="x" />
      </SettingRow>
      <SettingRow title={t("Maximale Preisabweichung")} description={t("Wie weit ein Preis ungünstig vom Mark-Preis abweichen darf.")}>
        <NumberInput className="w-36" value={dev} onChange={setDev} suffix="%" />
      </SettingRow>
    </SettingCard>
  );
}

export function LayoutSection() {
  const l = useLayout();
  const s = useSettings((x) => x.s);
  const save = useSettings((x) => x.save);
  if (!s) return null;
  return (
    <>
      <SettingCard title={t("Vorlage")}>
        <div className="grid grid-cols-5 gap-2 p-3">
          {PRESETS.map((p) => (
            <button
              key={p.id}
              onClick={() => l.applyPreset(p.id)}
              title={t(p.hint)}
              className={`rounded-control border px-2 py-2 text-data ${l.preset === p.id ? "border-accent text-primary" : "border-hairline text-secondary hover:border-strong"}`}
            >
              {t(p.name)}
            </button>
          ))}
        </div>
      </SettingCard>
      <SettingCard title={t("Trade-Seite")}>
        <SettingRow title={t("Order-Panel")} description={t("Auf welcher Seite die Ordermaske sitzt.")}>
          <Segmented
            className="w-44"
            value={l.panelSide}
            onChange={(v) => l.set({ panelSide: v })}
            options={[
              { id: "left", label: t("Links") },
              { id: "right", label: t("Rechts") },
            ]}
          />
        </SettingRow>
        <SettingRow title={t("Orderbuch und Trades")} description={t("Gestapelt, als Tabs oder nebeneinander.")}>
          <Segmented
            className="w-72"
            value={l.bookMode}
            onChange={(v) => l.set({ bookMode: v })}
            options={[
              { id: "stack", label: t("Gestapelt") },
              { id: "tabs", label: "Tabs" },
              { id: "split", label: t("Nebeneinander") },
            ]}
          />
        </SettingRow>
        <SettingRow title={t("Orderbuch")}>
          <Toggle checked={l.showBook} onChange={(v) => l.set({ showBook: v })} label={t("Orderbuch")} />
        </SettingRow>
        <SettingRow title="Trades">
          <Toggle checked={l.showTrades} onChange={(v) => l.set({ showTrades: v })} label="Trades" />
        </SettingRow>
        <SettingRow title={t("Konto-Übersicht")}>
          <Toggle checked={l.showAccount} onChange={(v) => l.set({ showAccount: v })} label={t("Konto-Übersicht")} />
        </SettingRow>
        <SettingRow title={t("Positionen und Orders")}>
          <Toggle checked={l.showBottom} onChange={(v) => l.set({ showBottom: v })} label={t("Positionen und Orders")} />
        </SettingRow>
        <SettingRow title={t("Favoriten-Leiste")} description={t("Unter der Navigation. Ohne Favoriten zeigt sie die Top-Märkte.")}>
          <Toggle checked={s.showTicker} onChange={(v) => void save({ showTicker: v })} label={t("Favoriten-Leiste")} />
        </SettingRow>
      </SettingCard>
      <Button variant="ghost" onClick={l.reset}>
        <RotateCcw size={14} strokeWidth={1.75} /> {t("Layout zurücksetzen")}
      </Button>
    </>
  );
}

export function AppearanceSection() {
  return (
    <>
      <SettingCard title={t("Sprache")}>
        <SettingRow title={t("Sprache der App")} description={t("Automatisch folgt der Sprache von macOS.")}>
          <LanguagePicker />
        </SettingRow>
      </SettingCard>
      <SettingCard title={t("Design und Farbe")}>
        <div className="p-4">
          <ThemePicker columns={3} />
        </div>
      </SettingCard>
      <SettingCard title={t("Einführung")}>
        <SettingRow title="Onboarding" description={t("Die Einrichtung mit Design, Layout, Wallet und Sicherheit erneut durchgehen.")}>
          <Button variant="outline" onClick={() => useOnboarding.getState().set(true)}>
            <Sparkles size={14} strokeWidth={1.75} /> {t("Starten")}
          </Button>
        </SettingRow>
        <SettingRow title={t("Geführte Tour")} description={t("In einer Minute zeigen lassen, wo im Terminal was ist.")}>
          <Button variant="outline" onClick={() => useTour.getState().start()}>
            <Compass size={14} strokeWidth={1.75} /> {t("Starten")}
          </Button>
        </SettingRow>
      </SettingCard>
    </>
  );
}

export function NotificationsSection() {
  const s = useSettings((x) => x.s);
  const save = useSettings((x) => x.save);
  if (!s) return null;
  return (
    <SettingCard title={t("Hinweise")}>
      <SettingRow title={t("Ton bei Fills")} description={t("Kurzer Ton, höher bei Kauf, tiefer bei Verkauf.")}>
        <Toggle checked={s.fillSound} onChange={(v) => void save({ fillSound: v })} label={t("Ton bei Fills")} />
      </SettingRow>
      <SettingRow title={t("Benachrichtigung bei Fills")} description={t("macOS-Mitteilung, auch wenn LTX im Hintergrund ist.")}>
        <Toggle checked={s.fillNotify} onChange={(v) => void save({ fillNotify: v })} label={t("Benachrichtigung bei Fills")} />
      </SettingRow>
      <SettingRow title={t("Preisalarme")} description={t("macOS-Mitteilung, wenn ein Alarm auslöst.")}>
        <Toggle checked={s.alertNotify} onChange={(v) => void save({ alertNotify: v })} label={t("Preisalarme")} />
      </SettingRow>
      <SettingRow title={t("Neue Listings")} description={t("Mitteilung, sobald Hyperliquid einen neuen Markt listet.")}>
        <Toggle checked={s.listingNotify} onChange={(v) => void save({ listingNotify: v })} label={t("Neue Listings")} />
      </SettingRow>
    </SettingCard>
  );
}

export function CacheSection() {
  return (
    <SettingCard title={t("Lokale Daten")}>
      <SettingRow title={t("Kerzen-Cache")} description={t("Zwischengespeicherte Kerzen für schnellen Chart-Start. Wird bei Bedarf neu geladen.")}>
        <Button variant="outline" onClick={() => ipc.clearCache().then(() => ok("Cache", t("Kerzen-Cache geleert"))).catch((e) => fail("Cache", e))}>
          <Trash2 size={14} strokeWidth={1.75} /> {t("Leeren")}
        </Button>
      </SettingRow>
      <SettingRow title={t("Marktliste")} description={t("Alle Perps und Spot-Paare jetzt neu von Hyperliquid laden.")}>
        <Button variant="outline" onClick={() => ipc.refreshUniverse().then(() => ok(t("Märkte"), t("Neu geladen"))).catch((e) => fail(t("Märkte"), e))}>
          <RefreshCw size={14} strokeWidth={1.75} /> {t("Neu laden")}
        </Button>
      </SettingRow>
      <SettingRow title={t("Was lokal liegt")} description={t("Märkte, Kerzen, Favoriten, Alarme, Einstellungen und Layouts in SQLite. Keys liegen nur in der macOS-Keychain.")} />
    </SettingCard>
  );
}

function UpdatesCard() {
  const s = useSettings((x) => x.s);
  const save = useSettings((x) => x.save);
  const st = useUpdate((x) => x.status);
  const setStatus = useUpdate((x) => x.set);
  const busy = st.state === "checking" || st.state === "downloading";
  const text =
    st.state === "checking"
      ? t("Suche nach Updates…")
      : st.state === "downloading"
        ? t("Lade Version {version} {progress}", { version: st.version, progress: st.progress != null ? `${st.progress}%` : "…" })
        : st.state === "ready"
          ? t("Version {version} ist installiert und nach einem Neustart aktiv.", { version: st.version })
          : st.state === "upToDate"
            ? t("LTX ist aktuell. Zuletzt geprüft {time}.", { time: new Date(st.at).toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" }) })
            : st.state === "failed"
              ? st.message
              : t("Noch nicht geprüft.");
  return (
    <SettingCard title={t("Updates")}>
      <SettingRow
        title={t("Automatisch aktualisieren")}
        description={t("Sucht beim Start und alle sechs Stunden nach einer neuen Version, prüft ihre Signatur und installiert sie im Hintergrund. Aktiv wird sie beim nächsten Start.")}
      >
        <Toggle checked={s?.autoUpdate ?? true} disabled={!s} onChange={(v) => void save({ autoUpdate: v })} label={t("Automatisch aktualisieren")} />
      </SettingRow>
      <SettingRow title={t("Version {version}", { version: __APP_VERSION__ })} description={<span className={st.state === "failed" ? "text-warning" : undefined}>{text}</span>}>
        {st.state === "ready" ? (
          <Button variant="primary" onClick={() => void ipc.restartApp()}>
            <RotateCw size={13} /> {t("Neu starten")}
          </Button>
        ) : (
          <Button disabled={busy} onClick={() => void ipc.checkUpdate().then(setStatus)}>
            <RefreshCw size={13} className={busy ? "animate-spin" : undefined} /> {t("Jetzt prüfen")}
          </Button>
        )}
      </SettingRow>
    </SettingCard>
  );
}

export function AboutSection() {
  return (
    <>
      <div className="mb-4 flex flex-col items-start gap-3 rounded-panel border border-hairline bg-panel p-5">
        <LogoFull height={28} />
        <p className="text-data leading-5 text-secondary">
          {t("Privates, lokales Trading-Terminal für Hyperliquid. Kein Server, keine Telemetrie. Private Keys liegen nur im Rust-Core und in der macOS-Keychain.")}
        </p>
        <span className="rounded-full bg-elevated px-2 py-0.5 text-label tnum text-secondary">Version {__APP_VERSION__}</span>
      </div>
      <UpdatesCard />
      <SettingCard title={t("Drittkomponenten")}>
        <SettingRow title="TradingView Lightweight Charts™" description="Apache-2.0 · Copyright © 2025 TradingView, Inc. · https://www.tradingview.com/" />
        <SettingRow title={t("Coin-Icons")} description={t("web3icons, MIT-Lizenz")} />
        <SettingRow title={t("Schrift Inter")} description="SIL Open Font License 1.1" />
        <SettingRow title={t("Schrift JetBrains Mono")} description="SIL Open Font License 1.1" />
        <SettingRow title="Icons" description={t("Lucide, ISC-Lizenz")} />
        <SettingRow title={t("Weitere")} description={t("Tauri, React, Zustand, Tailwind CSS, alloy, tokio, rust_decimal, resvg und andere Open-Source-Pakete")} />
      </SettingCard>
    </>
  );
}
