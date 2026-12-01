import { useState, type ReactNode } from "react";
import { LanguagePicker } from "../components/LanguagePicker";
import { create } from "zustand";
import {
  ArrowLeft,
  ArrowRight,
  Bell,
  Command,
  Crosshair,
  Gauge,
  KeyRound,
  LayoutDashboard,
  Lock,
  MousePointerClick,
  OctagonX,
  Palette,
  Rocket,
  ShieldCheck,
  Sparkles,
  Timer,
  Wallet,
  Zap,
} from "lucide-react";
import { LogoMark } from "../components/Logo";
import { PRESETS, useLayout } from "../stores/layout";
import { useSettings } from "../stores/settings";
import { ThemePicker } from "../components/settings/ThemePicker";
import { WalletsSection } from "../components/settings/WalletsSection";
import { RiskSection } from "../components/settings/GeneralSections";
import { useTour } from "./Tour";
import { t } from "../lib/i18n";

export const useOnboarding = create<{ open: boolean; set: (o: boolean) => void }>((set) => ({ open: false, set: (open) => set({ open }) }));

const STEPS = [
  { id: "welcome", label: "Willkommen", icon: Sparkles },
  { id: "design", label: "Design", icon: Palette },
  { id: "layout", label: "Layout", icon: LayoutDashboard },
  { id: "wallet", label: "Wallet", icon: Wallet },
  { id: "safety", label: "Sicherheit", icon: ShieldCheck },
  { id: "pro", label: "Profi-Werkzeuge", icon: Zap },
  { id: "done", label: "Los geht's", icon: Rocket },
] as const;

function Feature({ icon: Icon, title, body }: { icon: typeof Zap; title: string; body: string }) {
  return (
    <div className="flex flex-col gap-2 rounded-panel border border-hairline bg-panel p-4 fade-in">
      <span className="flex size-9 items-center justify-center rounded-control bg-elevated text-accent">
        <Icon size={18} strokeWidth={1.75} />
      </span>
      <span className="text-nav font-semibold text-primary">{title}</span>
      <span className="text-data leading-5 text-secondary">{body}</span>
    </div>
  );
}

function Kbd({ children }: { children: ReactNode }) {
  return <kbd className="rounded-control border border-strong bg-elevated px-1.5 py-0.5 text-label tnum text-primary">{children}</kbd>;
}

function Title({ kicker, title, sub }: { kicker: string; title: string; sub: string }) {
  return (
    <div className="flex flex-col gap-2 fade-in">
      <span className="text-label font-semibold uppercase tracking-[0.18em] text-accent">{kicker}</span>
      <h1 className="text-[28px] font-semibold leading-9 tracking-tight text-primary">{title}</h1>
      <p className="max-w-2xl text-input leading-6 text-secondary">{sub}</p>
    </div>
  );
}

export function Onboarding({ onClose }: { onClose: () => void }) {
  const [step, setStep] = useState(0);
  const save = useSettings((s) => s.save);
  const layout = useLayout();
  const id = STEPS[step]!.id;
  const finish = async (tour: boolean) => {
    await save({ onboarded: true });
    onClose();
    if (tour) setTimeout(() => useTour.getState().start(), 300);
  };

  return (
    <div className="fixed inset-0 z-[250] flex bg-base">
      <div
        className="pointer-events-none absolute inset-0 opacity-60"
        style={{
          backgroundImage:
            "radial-gradient(ellipse 60% 50% at 70% 0%, color-mix(in srgb, var(--color-accent) 16%, transparent), transparent 70%), linear-gradient(var(--color-hairline) 1px, transparent 1px), linear-gradient(90deg, var(--color-hairline) 1px, transparent 1px)",
          backgroundSize: "100% 100%, 48px 48px, 48px 48px",
          maskImage: "linear-gradient(to bottom, black 30%, transparent 95%)",
        }}
      />
      <aside data-tauri-drag-region className="relative z-10 flex w-64 shrink-0 flex-col gap-1 border-r border-hairline bg-panel/80 px-4 pb-6 pt-14">
        <LogoMark size={40} className="mb-6" />
        {STEPS.map((s, i) => {
          const Icon = s.icon;
          const state = i < step ? "done" : i === step ? "now" : "next";
          return (
            <button
              key={s.id}
              onClick={() => i <= step && setStep(i)}
              className={`flex h-9 items-center gap-3 rounded-control px-2 text-nav ${
                state === "now" ? "bg-hover text-primary" : state === "done" ? "text-secondary hover:text-primary" : "text-muted"
              }`}
            >
              <span
                className={`flex size-6 items-center justify-center rounded-full border ${
                  state === "now" ? "border-accent text-accent" : state === "done" ? "border-accent bg-accent text-accent-on" : "border-strong"
                }`}
              >
                <Icon size={13} strokeWidth={2} />
              </span>
              {t(s.label)}
            </button>
          );
        })}
        <div className="flex-1" />
        <button onClick={() => void finish(false)} className="text-left text-label text-muted hover:text-primary">
          {t("Onboarding überspringen")}
        </button>
      </aside>

      <main className="relative z-10 flex min-w-0 flex-1 flex-col">
        <div data-tauri-drag-region className="h-10 shrink-0" />
        <div className="flex min-h-0 flex-1 flex-col overflow-y-auto px-12 pb-8" key={id}>
          <div className="mx-auto my-auto flex w-full max-w-5xl flex-col gap-8 py-6 2xl:max-w-6xl">
            {id === "welcome" && (
              <>
                <div className="flex items-center gap-6 fade-in">
                  <div className="relative">
                    <LogoMark size={96} className="relative z-10" />
                    <div className="absolute inset-0 animate-ping rounded-[22%] bg-accent opacity-20" />
                  </div>
                  <Title
                    kicker={t("Willkommen")}
                    title={t("Dein Trading-Terminal. Lokal, schnell, kompromisslos.")}
                    sub={t("LTX handelt direkt auf Hyperliquid. Kein Server dazwischen, keine Telemetrie, kein Konto bei uns. In zwei Minuten ist alles so eingerichtet, wie du arbeiten willst.")}
                  />
                </div>
                <div className="grid grid-cols-3 gap-4">
                  <Feature icon={Lock} title={t("Non-custodial")} body={t("Dein Haupt-Key bleibt in deiner Wallet. LTX hält nur einen Agent-Key, sicher in der macOS-Keychain.")} />
                  <Feature icon={Gauge} title={t("Rust-Core in Echtzeit")} body={t("Orderbuch, Signaturen und Risiko-Prüfung laufen nativ. Marktdaten kommen mit 60 fps.")} />
                  <Feature icon={Crosshair} title={t("Profi-Werkzeuge")} body={t("Chart-Trading, Scale und TWAP, Kill-Switch, Dead-Man-Switch, Hotkeys und Befehlspalette.")} />
                </div>
                <LanguagePicker />
              </>
            )}
            {id === "design" && (
              <>
                <Title kicker={t("Schritt {n}", { n: 1 })} title={t("Wähle dein Design")} sub={t("Fünf Designs, alle auf Lesbarkeit getrimmt. Die Vorschau gilt sofort für die ganze App und lässt sich später jederzeit oben rechts wechseln.")} />
                <ThemePicker />
              </>
            )}
            {id === "layout" && (
              <>
                <Title kicker={t("Schritt {n}", { n: 2 })} title={t("Wie willst du traden?")} sub={t("Wähle eine Vorlage. Danach kannst du Module ein- und ausblenden und alle Panels an den Kanten ziehen. LTX merkt sich dein Layout.")} />
                <div className="grid grid-cols-5 gap-3">
                  {PRESETS.map((p) => {
                    const on = layout.preset === p.id;
                    return (
                      <button
                        key={p.id}
                        onClick={() => layout.applyPreset(p.id)}
                        className={`flex flex-col gap-3 rounded-panel border p-3 text-left transition-all ${on ? "border-accent" : "border-hairline hover:border-strong"}`}
                        style={on ? { boxShadow: "0 0 24px color-mix(in srgb, var(--color-accent) 25%, transparent)" } : undefined}
                      >
                        <PresetArt id={p.id} />
                        <span className="text-data font-semibold text-primary">{t(p.name)}</span>
                        <span className="text-label leading-4 text-muted">{t(p.hint)}</span>
                      </button>
                    );
                  })}
                </div>
              </>
            )}
            {id === "wallet" && (
              <>
                <Title
                  kicker={t("Schritt {n}", { n: 3 })}
                  title={t("Verbinde deine Wallet")}
                  sub={t("Phantom, Ledger per USB, alle anderen Wallets per WalletConnect, eine API-Wallet oder erst einmal nur beobachten. Du kannst das auch überspringen und später in den Einstellungen nachholen.")}
                />
                <div className="grid grid-cols-3 gap-4">
                  <Feature icon={ShieldCheck} title={t("Dein Key bleibt bei dir")} body={t("Die Wallet signiert einmalig die Freigabe eines lokalen Agent-Keys. Auszahlungen bestätigst du immer in der Wallet.")} />
                  <Feature icon={KeyRound} title={t("Keychain statt Datei")} body={t("Agent-Keys liegen nur in der macOS-Keychain, nie im Frontend, nie in Logs, nie auf der Festplatte.")} />
                  <Feature icon={MousePointerClick} title={t("Danach ohne Rückfragen")} body={t("Orders signiert LTX lokal in Millisekunden, ohne dass deine Wallet jedes Mal aufpoppt.")} />
                </div>
                <div className="rounded-panel border border-hairline bg-panel p-5">
                  <WalletsSection />
                </div>
              </>
            )}
            {id === "safety" && (
              <>
                <Title
                  kicker={t("Schritt {n}", { n: 4 })}
                  title={t("Sicherheit zuerst")}
                  sub={t("LTX startet im Testnet. Jede Order läuft im Core durch eine Risiko-Prüfung, bevor sie signiert wird. Lege hier deine Grenzen fest.")}
                />
                <div className="grid grid-cols-3 gap-4">
                  <Feature icon={ShieldCheck} title={t("Testnet als Standard")} body={t("Mainnet wird erst nach der Testphase freigeschaltet, über einen bewussten Schalter.")} />
                  <Feature icon={OctagonX} title={t("Kill-Switch")} body={t("Ein Klick mit Bestätigung storniert alle Orders und schließt alle Positionen.")} />
                  <Feature icon={Timer} title={t("Dead-Man-Switch")} body={t("Bricht die Verbindung ab, storniert Hyperliquid deine offenen Orders nach Ablauf automatisch.")} />
                </div>
                <div className="rounded-panel border border-hairline bg-panel p-5">
                  <RiskSection />
                </div>
              </>
            )}
            {id === "pro" && (
              <>
                <Title kicker={t("Schritt {n}", { n: 5 })} title={t("Werkzeuge für Profis")} sub={t("Alles Wichtige ist ohne Maus erreichbar. Hotkeys belegst du in den Einstellungen frei; Order-Hotkeys sind aus Sicherheitsgründen zunächst aus.")} />
                <div className="grid grid-cols-2 gap-4">
                  <ProTip icon={Command} title={t("Befehlspalette")} keys={["⌘", "K"]} body={t("Symbol, Seite oder Aktion suchen und mit Enter ausführen.")} />
                  <ProTip icon={MousePointerClick} title={t("Preis aus Chart und Buch")} keys={["⌥", t("Klick")]} body={t("⌥-Klick in den Chart oder ein Klick ins Orderbuch übernimmt den Preis ins Order-Panel.")} />
                  <ProTip icon={Crosshair} title={t("Orders im Chart verschieben")} keys={[t("Ziehen")]} body={t("Orderlinien mit der Maus ziehen, LTX ändert die Order nach Risiko-Prüfung.")} />
                  <ProTip icon={Zap} title={t("One-Click-Modus")} keys={[t("Order-Panel")]} body={t("Ohne Bestätigungsdialog senden, wenn jede Millisekunde zählt. Standard: aus.")} />
                  <ProTip icon={Bell} title={t("Preisalarme")} keys={[t("Glocke")]} body={t("Lokale Alarme mit macOS-Benachrichtigung, auch wenn das Fenster im Hintergrund ist.")} />
                  <ProTip icon={LayoutDashboard} title={t("Seiten wechseln")} keys={["⌘", "1 – 5"]} body={t("Perps, Spot, Markets, Portfolio und Orders direkt per Tastatur.")} />
                </div>
              </>
            )}
            {id === "done" && (
              <div className="flex flex-col items-center gap-6 pt-10 text-center fade-in">
                <div className="relative">
                  <LogoMark size={80} className="relative z-10" />
                  <div className="absolute inset-0 animate-ping rounded-[22%] bg-accent opacity-25" />
                </div>
                <h1 className="text-[32px] font-semibold tracking-tight text-primary">{t("Alles bereit.")}</h1>
                <p className="max-w-xl text-input leading-6 text-secondary">
                  {t("Die kurze Tour zeigt dir in einer Minute, wo was ist. Du kannst sie jederzeit in den Einstellungen erneut starten.")}
                </p>
                <div className="flex gap-3">
                  <button
                    onClick={() => void finish(true)}
                    autoFocus
                    className="flex h-11 items-center gap-2 rounded-panel bg-accent px-6 text-nav font-semibold text-accent-on"
                    style={{ boxShadow: "0 0 32px color-mix(in srgb, var(--color-accent) 45%, transparent)" }}
                  >
                    <Rocket size={18} /> {t("Tour starten")}
                  </button>
                  <button onClick={() => void finish(false)} className="flex h-11 items-center rounded-panel border border-strong px-6 text-nav text-primary hover:bg-hover">
                    {t("Direkt loslegen")}
                  </button>
                </div>
              </div>
            )}
          </div>
        </div>
        {id !== "done" && (
          <footer className="flex h-16 shrink-0 items-center justify-between border-t border-hairline bg-panel/80 px-12">
            <button
              onClick={() => setStep((s) => Math.max(0, s - 1))}
              disabled={step === 0}
              className="flex h-9 items-center gap-2 rounded-control px-3 text-nav text-secondary hover:text-primary disabled:opacity-0"
            >
              <ArrowLeft size={16} /> {t("Zurück")}
            </button>
            <div className="flex items-center gap-1.5">
              {STEPS.map((s, i) => (
                <span key={s.id} className={`h-1.5 rounded-full transition-all ${i === step ? "w-6 bg-accent" : i < step ? "w-1.5 bg-accent" : "w-1.5 bg-strong"}`} />
              ))}
            </div>
            <button
              onClick={() => setStep((s) => Math.min(STEPS.length - 1, s + 1))}
              className="flex h-9 items-center gap-2 rounded-control bg-accent px-4 text-nav font-semibold text-accent-on"
            >
              {step === 0 ? t("Einrichten") : id === "wallet" ? t("Weiter (auch ohne Wallet)") : t("Weiter")} <ArrowRight size={16} />
            </button>
          </footer>
        )}
      </main>
    </div>
  );
}

function ProTip({ icon: Icon, title, keys, body }: { icon: typeof Zap; title: string; keys: string[]; body: string }) {
  return (
    <div className="flex gap-4 rounded-panel border border-hairline bg-panel p-4 fade-in">
      <span className="flex size-9 shrink-0 items-center justify-center rounded-control bg-elevated text-accent">
        <Icon size={18} strokeWidth={1.75} />
      </span>
      <div className="flex flex-col gap-1.5">
        <div className="flex items-center gap-2">
          <span className="text-nav font-semibold text-primary">{title}</span>
          <span className="flex gap-1">
            {keys.map((k) => (
              <Kbd key={k}>{k}</Kbd>
            ))}
          </span>
        </div>
        <span className="text-data leading-5 text-secondary">{body}</span>
      </div>
    </div>
  );
}

function PresetArt({ id }: { id: string }) {
  const p = PRESETS.find((x) => x.id === id)!.l;
  const b = "rounded-[3px] bg-strong";
  const order = <div className="w-5 rounded-[3px]" style={{ background: "var(--color-accent)", opacity: 0.75 }} />;
  return (
    <div className="flex h-20 gap-[3px] rounded-control border border-hairline bg-base p-1.5">
      {p.panelSide === "left" && order}
      <div className="flex flex-1 flex-col gap-[3px]">
        <div className="flex flex-1 gap-[3px]">
          <div className={`${b} flex-1`} />
          {p.showBook &&
            (p.bookMode === "split" ? (
              <>
                <div className={`${b} w-5`} />
                {p.showTrades && <div className={`${b} w-4`} />}
              </>
            ) : (
              <div className="flex w-5 flex-col gap-[3px]">
                <div className={`${b} flex-[3]`} />
                {p.showTrades && p.bookMode === "stack" && <div className={`${b} flex-[2]`} />}
              </div>
            ))}
        </div>
        {p.showBottom && <div className={`${b} h-3`} />}
      </div>
      {p.panelSide === "right" && order}
    </div>
  );
}
