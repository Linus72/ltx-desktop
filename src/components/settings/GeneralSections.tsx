import { useState } from "react";
import { Compass, Lock, RotateCcw, Sparkles, Trash2, RefreshCw, TriangleAlert } from "lucide-react";
import { errorText, ipc } from "../../lib/ipc";
import { useSettings } from "../../stores/settings";
import { PRESETS, useLayout } from "../../stores/layout";
import { useNotices } from "../../stores/notices";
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
        title={s.mainnetUnlocked ? "Freigeschaltet" : "Gesperrt"}
        warn={s.mainnetUnlocked}
        description={
          s.mainnetUnlocked
            ? "Orders auf Mainnet bewegen echtes Geld. Jede Order läuft vorher durch die Risikolimits."
            : "Solange gesperrt, signiert und sendet LTX nichts auf Mainnet."
        }
      >
        {s.mainnetUnlocked ? (
          <Button variant="outline" onClick={() => void setMainnet(false).then(() => ok("Mainnet", "Wieder gesperrt"), (e) => fail("Mainnet", e))}>
            <Lock size={13} /> Wieder sperren
          </Button>
        ) : (
          <Button variant="outline" className="border-warning/60 text-warning" onClick={() => setOpen(true)}>
            <TriangleAlert size={13} /> Mainnet freischalten…
          </Button>
        )}
      </SettingRow>
      {open && (
        <Dialog title="Mainnet freischalten" onClose={close} width={440}>
          <div className="flex flex-col gap-3 text-data text-secondary">
            <div className="flex gap-2 rounded-control border border-warning/40 bg-warning/10 p-3 text-warning">
              <TriangleAlert size={16} className="mt-0.5 shrink-0" />
              <span>Auf Mainnet handelst du mit echtem Geld. Verluste sind real und lassen sich nicht rückgängig machen.</span>
            </div>
            <span>Diese Risikolimits gelten für jede Order und lassen sich unter Handel → Risikolimits ändern:</span>
            <div className="grid grid-cols-3 gap-2">
              <StatTile label="Max. Ordergröße" value={`${s.risk.maxOrderUsd} USD`} />
              <StatTile label="Max. Hebel" value={`${s.risk.maxLeverage}x`} />
              <StatTile label="Max. Abweichung" value={`${s.risk.maxPriceDeviationPct} %`} />
            </div>
            <Checkbox checked={ack} onChange={setAck} label="Ich verstehe, dass Mainnet-Orders echtes Geld bewegen." />
            <label className="flex flex-col gap-1">
              <span className="text-label text-muted">Zur Bestätigung MAINNET eintippen</span>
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
                Abbrechen
              </Button>
              <Button
                variant="outline"
                className="border-warning text-warning"
                disabled={!ack || phrase.trim() !== "MAINNET"}
                onClick={() =>
                  void setMainnet(true, phrase).then(
                    () => {
                      close();
                      ok("Mainnet", "Freigeschaltet. Oben unter Aktives Netz umschalten.");
                    },
                    (e) => fail("Mainnet", e),
                  )
                }
              >
                Freischalten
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
          label="Verbindung"
          value={conn.status === "connected" ? (conn.stale ? "Veraltet" : "Verbunden") : conn.status === "connecting" ? "Verbinde…" : "Getrennt"}
          tone={conn.status === "connected" && !conn.stale ? "good" : conn.status === "disconnected" ? "bad" : "warn"}
        />
        <StatTile label="Latenz (WebSocket)" value={conn.latencyMs != null ? `${conn.latencyMs} ms` : "–"} />
        <StatTile label="Reconnects" value={conn.reconnects} />
      </div>
      <div className="mb-4 grid grid-cols-3 gap-3">
        <StatTile label="Letzte Order gesamt" value={last ? `${last.totalMs} ms` : "–"} tone={last ? "info" : undefined} />
        <StatTile label="Davon Core" value={last ? fmtCore(last.coreUs) : "–"} />
        <StatTile label="Transport" value={last ? (last.viaWs ? "WebSocket" : "HTTPS") : "–"} />
      </div>
      <SettingCard title="Netz">
        <SettingRow
          title="Aktives Netz"
          description={
            s.mainnetUnlocked
              ? "Mainnet ist freigeschaltet. Beim Wechsel werden Verbindung, Märkte und Konto neu geladen."
              : "Mainnet ist gesperrt. Unten bewusst freischalten."
          }
        >
          <Segmented
            className="w-52"
            value={s.network}
            onChange={(v) =>
              void save({ network: v }).then(() => ok("Netz", v === "mainnet" ? "Mainnet aktiv: echtes Geld" : "Testnet aktiv"))
            }
            options={[
              { id: "testnet", label: "Testnet" },
              { id: "mainnet", label: "Mainnet", disabled: !s.mainnetUnlocked },
            ]}
          />
        </SettingRow>
        <SettingRow
          title="Erlaubte Verbindungen"
          description="api.hyperliquid.xyz, api.hyperliquid-testnet.xyz, das WalletConnect-Relay und für Phantom nur 127.0.0.1."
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
      <SettingCard title="Order-Eingabe">
        <SettingRow title="One-Click-Modus" description="Orders ohne Bestätigungsdialog senden. Die Risiko-Prüfung läuft trotzdem immer." warn={s.oneClick}>
          <Toggle checked={s.oneClick} onChange={(v) => void save({ oneClick: v })} label="One-Click-Modus" />
        </SettingRow>
        <SettingRow title="Slippage für Market-Orders" description="Grenzpreis der IOC-Order relativ zum aktuellen Preis.">
          <NumberInput className="w-28" value={slip} onChange={setSlip} suffix="%" />
          <Button variant="outline" className="h-input" onClick={() => void save({ slippagePct: slip || "1" }).then(() => ok("Handel", "Slippage gespeichert"))}>
            Speichern
          </Button>
        </SettingRow>
      </SettingCard>
      <SettingCard title="Marktdaten">
        <SettingRow title="Orderbuch-Tiefe" description="Stufen je Seite, die der Core an die Oberfläche liefert.">
          <Segmented
            className="w-44"
            value={String(s.bookDepth)}
            onChange={(v) => void save({ bookDepth: Number(v) })}
            options={["10", "20", "50"].map((v) => ({ id: v, label: v }))}
          />
        </SettingRow>
        <SettingRow
          title="Bildrate"
          description="Wie oft Orderbuch, Tape und Kerze neu gezeichnet werden. 60 fps wirkt flüssiger, 30 fps spart Akku."
        >
          <Segmented
            className="w-44"
            value={String(s.feedFps)}
            onChange={(v) => void save({ feedFps: Number(v) })}
            options={["30", "60"].map((v) => ({ id: v, label: `${v} fps` }))}
          />
        </SettingRow>
        <SettingRow title="Tape-Mindestgröße" description="Kleinere Trades ausblenden. Das CVD zählt sie trotzdem.">
          <NumberInput className="w-32" value={tape} onChange={setTape} suffix="USD" />
          <Button variant="outline" className="h-input" onClick={() => void save({ tapeMinUsd: tape || "0" }).then(() => ok("Handel", "Tape-Filter gespeichert"))}>
            Speichern
          </Button>
        </SettingRow>
      </SettingCard>
      <SettingCard title="Absicherung">
        <SettingRow
          title="Dead-Man-Switch"
          description="LTX erneuert laufend eine geplante Stornierung. Bricht die Verbindung ab, storniert Hyperliquid alle offenen Orders nach Ablauf."
        >
          {s.deadManSecs != null && <NumberInput className="w-24" value={secs} onChange={setSecs} suffix="s" />}
          <Toggle
            checked={s.deadManSecs != null}
            label="Dead-Man-Switch"
            onChange={(v) =>
              void ipc
                .setDeadMan(v ? Math.max(10, Number(secs) || 60) : null)
                .then((next) => useSettings.setState({ s: next }))
                .catch((e) => fail("Dead-Man-Switch", e))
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
      title="Grenzen je Order"
      footer={
        <div className="flex items-center justify-between">
          <span className="text-label text-muted">Gilt für jede Order, auch per Hotkey, One-Click und Chart.</span>
          <Button
            variant="primary"
            disabled={!dirty}
            onClick={() =>
              void save({ risk: { maxOrderUsd: maxUsd || "0", maxLeverage: Math.max(1, Number(maxLev) || 1), maxPriceDeviationPct: dev || "1" } }).then(() =>
                ok("Risikolimits", "Gespeichert"),
              )
            }
          >
            Speichern
          </Button>
        </div>
      }
    >
      <SettingRow title="Maximale Ordergröße" description="Summe der nicht reduzierenden Orders in USD. Schließen ist immer erlaubt.">
        <NumberInput className="w-36" value={maxUsd} onChange={setMaxUsd} suffix="USD" />
      </SettingRow>
      <SettingRow title="Maximaler Hebel" description="Zusätzlich zum Maximum des Markts.">
        <NumberInput className="w-36" value={maxLev} onChange={setMaxLev} suffix="x" />
      </SettingRow>
      <SettingRow title="Maximale Preisabweichung" description="Wie weit ein Preis ungünstig vom Mark-Preis abweichen darf.">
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
      <SettingCard title="Vorlage">
        <div className="grid grid-cols-5 gap-2 p-3">
          {PRESETS.map((p) => (
            <button
              key={p.id}
              onClick={() => l.applyPreset(p.id)}
              title={p.hint}
              className={`rounded-control border px-2 py-2 text-data ${l.preset === p.id ? "border-accent text-primary" : "border-hairline text-secondary hover:border-strong"}`}
            >
              {p.name}
            </button>
          ))}
        </div>
      </SettingCard>
      <SettingCard title="Trade-Seite">
        <SettingRow title="Order-Panel" description="Auf welcher Seite die Ordermaske sitzt.">
          <Segmented
            className="w-44"
            value={l.panelSide}
            onChange={(v) => l.set({ panelSide: v })}
            options={[
              { id: "left", label: "Links" },
              { id: "right", label: "Rechts" },
            ]}
          />
        </SettingRow>
        <SettingRow title="Orderbuch und Trades" description="Gestapelt, als Tabs oder nebeneinander.">
          <Segmented
            className="w-72"
            value={l.bookMode}
            onChange={(v) => l.set({ bookMode: v })}
            options={[
              { id: "stack", label: "Gestapelt" },
              { id: "tabs", label: "Tabs" },
              { id: "split", label: "Nebeneinander" },
            ]}
          />
        </SettingRow>
        <SettingRow title="Orderbuch">
          <Toggle checked={l.showBook} onChange={(v) => l.set({ showBook: v })} label="Orderbuch" />
        </SettingRow>
        <SettingRow title="Trades">
          <Toggle checked={l.showTrades} onChange={(v) => l.set({ showTrades: v })} label="Trades" />
        </SettingRow>
        <SettingRow title="Konto-Übersicht">
          <Toggle checked={l.showAccount} onChange={(v) => l.set({ showAccount: v })} label="Konto-Übersicht" />
        </SettingRow>
        <SettingRow title="Positionen und Orders">
          <Toggle checked={l.showBottom} onChange={(v) => l.set({ showBottom: v })} label="Positionen und Orders" />
        </SettingRow>
        <SettingRow title="Favoriten-Leiste" description="Unter der Navigation. Ohne Favoriten zeigt sie die Top-Märkte.">
          <Toggle checked={s.showTicker} onChange={(v) => void save({ showTicker: v })} label="Favoriten-Leiste" />
        </SettingRow>
      </SettingCard>
      <Button variant="ghost" onClick={l.reset}>
        <RotateCcw size={14} strokeWidth={1.75} /> Layout zurücksetzen
      </Button>
    </>
  );
}

export function AppearanceSection() {
  return (
    <>
      <SettingCard title="Sprache">
        <SettingRow title="Sprache der App" description="Automatisch folgt der Sprache von macOS.">
          <LanguagePicker />
        </SettingRow>
      </SettingCard>
      <SettingCard title="Design und Farbe">
        <div className="p-4">
          <ThemePicker columns={3} />
        </div>
      </SettingCard>
      <SettingCard title="Einführung">
        <SettingRow title="Onboarding" description="Die Einrichtung mit Design, Layout, Wallet und Sicherheit erneut durchgehen.">
          <Button variant="outline" onClick={() => useOnboarding.getState().set(true)}>
            <Sparkles size={14} strokeWidth={1.75} /> Starten
          </Button>
        </SettingRow>
        <SettingRow title="Geführte Tour" description="In einer Minute zeigen lassen, wo im Terminal was ist.">
          <Button variant="outline" onClick={() => useTour.getState().start()}>
            <Compass size={14} strokeWidth={1.75} /> Starten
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
    <SettingCard title="Hinweise">
      <SettingRow title="Ton bei Fills" description="Kurzer Ton, höher bei Kauf, tiefer bei Verkauf.">
        <Toggle checked={s.fillSound} onChange={(v) => void save({ fillSound: v })} label="Ton bei Fills" />
      </SettingRow>
      <SettingRow title="Benachrichtigung bei Fills" description="macOS-Mitteilung, auch wenn LTX im Hintergrund ist.">
        <Toggle checked={s.fillNotify} onChange={(v) => void save({ fillNotify: v })} label="Benachrichtigung bei Fills" />
      </SettingRow>
      <SettingRow title="Preisalarme" description="macOS-Mitteilung, wenn ein Alarm auslöst.">
        <Toggle checked={s.alertNotify} onChange={(v) => void save({ alertNotify: v })} label="Preisalarme" />
      </SettingRow>
      <SettingRow title="Neue Listings" description="Mitteilung, sobald Hyperliquid einen neuen Markt listet.">
        <Toggle checked={s.listingNotify} onChange={(v) => void save({ listingNotify: v })} label="Neue Listings" />
      </SettingRow>
    </SettingCard>
  );
}

export function CacheSection() {
  return (
    <SettingCard title="Lokale Daten">
      <SettingRow title="Kerzen-Cache" description="Zwischengespeicherte Kerzen für schnellen Chart-Start. Wird bei Bedarf neu geladen.">
        <Button variant="outline" onClick={() => ipc.clearCache().then(() => ok("Cache", "Kerzen-Cache geleert")).catch((e) => fail("Cache", e))}>
          <Trash2 size={14} strokeWidth={1.75} /> Leeren
        </Button>
      </SettingRow>
      <SettingRow title="Marktliste" description="Alle Perps und Spot-Paare jetzt neu von Hyperliquid laden.">
        <Button variant="outline" onClick={() => ipc.refreshUniverse().then(() => ok("Märkte", "Neu geladen")).catch((e) => fail("Märkte", e))}>
          <RefreshCw size={14} strokeWidth={1.75} /> Neu laden
        </Button>
      </SettingRow>
      <SettingRow title="Was lokal liegt" description="Märkte, Kerzen, Favoriten, Alarme, Einstellungen und Layouts in SQLite. Keys liegen nur in der macOS-Keychain." />
    </SettingCard>
  );
}

export function AboutSection() {
  return (
    <>
      <div className="mb-4 flex flex-col items-start gap-3 rounded-panel border border-hairline bg-panel p-5">
        <LogoFull height={28} />
        <p className="text-data leading-5 text-secondary">
          Privates, lokales Trading-Terminal für Hyperliquid. Kein Server, keine Telemetrie. Private Keys liegen nur im Rust-Core und in der
          macOS-Keychain.
        </p>
        <span className="rounded-full bg-elevated px-2 py-0.5 text-label tnum text-secondary">Version {__APP_VERSION__}</span>
      </div>
      <SettingCard title="Drittkomponenten">
        <SettingRow title="TradingView Lightweight Charts™" description="Apache-2.0 · Copyright © 2025 TradingView, Inc. · https://www.tradingview.com/" />
        <SettingRow title="Coin-Icons" description="web3icons, MIT-Lizenz" />
        <SettingRow title="Schrift Inter" description="SIL Open Font License 1.1" />
        <SettingRow title="Icons" description="Lucide, ISC-Lizenz" />
        <SettingRow title="Weitere" description="Tauri, React, Zustand, Tailwind CSS, alloy, tokio, rust_decimal, resvg und andere Open-Source-Pakete" />
      </SettingCard>
    </>
  );
}
