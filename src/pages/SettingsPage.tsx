import { useEffect, useMemo, useState, type ReactNode } from "react";
import {
  BadgeCheck,
  Bell,
  Database,
  Fingerprint,
  Info,
  Keyboard,
  LayoutDashboard,
  Network,
  Palette,
  Puzzle,
  Scale,
  Search,
  Send,
  Shield,
  ShieldCheck,
  SlidersHorizontal,
  Wallet,
  type LucideIcon,
} from "lucide-react";
import { WalletsSection } from "../components/settings/WalletsSection";
import { RiskRulesSection } from "../components/settings/RiskRulesSection";
import { ProSection } from "../components/settings/ProSection";
import { RemoteSection, SecuritySection } from "../components/settings/SecuritySections";
import { PluginsSection } from "../components/settings/PluginsSection";
import { LicenseSection } from "../components/settings/LicenseSection";
import { ProGate } from "../components/license/ProGate";
import { useNav } from "../stores/nav";
import { HotkeysSection } from "../components/settings/HotkeysSection";
import {
  AboutSection,
  AppearanceSection,
  CacheSection,
  LayoutSection,
  NetworkSection,
  NotificationsSection,
  RiskSection,
  TradingSection,
} from "../components/settings/GeneralSections";
import { SectionHeader } from "../components/settings/kit";
import { t } from "../lib/i18n";

interface Sec {
  id: string;
  group: string;
  label: string;
  icon: LucideIcon;
  description: string;
  keywords: string;
  render: () => ReactNode;
}

const SECTIONS: Sec[] = [
  {
    id: "wallets",
    group: "Konto",
    label: "Wallets und Konten",
    icon: Wallet,
    description: "Phantom, Ledger per USB, WalletConnect, API-Wallet oder nur beobachten. Keys liegen nur in der macOS-Keychain.",
    keywords: "wallet phantom ledger usb hardware walletconnect api key konto sub-account reown account accounts watch read-only keychain",
    render: () => <WalletsSection />,
  },
  {
    id: "license",
    group: "Konto",
    label: "Lizenz",
    icon: BadgeCheck,
    description: "LTX Pro freischalten. Die Lizenz wird offline geprüft und liegt im macOS-Schlüsselbund.",
    keywords: "lizenz pro freischalten schlüssel kaufen abo gültig license key unlock buy subscription valid",
    render: () => <LicenseSection />,
  },
  {
    id: "security",
    group: "Konto",
    label: "Sicherheit||security",
    icon: Fingerprint,
    description: "Touch ID für große Mainnet-Orders, Risiko-Änderungen, Netzwechsel und Schlüssel. App-Sperre nach Inaktivität.",
    keywords: "sicherheit touch id passwort sperre inaktivität sperrbildschirm mainnet schlüssel security password lock idle inactivity lock screen keys",
    render: () => <SecuritySection />,
  },
  {
    id: "remote",
    group: "Konto",
    label: "Fernbedienung",
    icon: Send,
    description: "Telegram-Bot für Status, Notfall-Befehle und Alarme aufs Handy.",
    keywords: "telegram bot handy fernbedienung alarm flat cancel sperren chat token phone remote control alerts lock",
    render: () => (
      <ProGate what={t("Die Telegram-Fernbedienung")}>
        <RemoteSection />
      </ProGate>
    ),
  },
  {
    id: "trading",
    group: "Handel",
    label: "Handel",
    icon: SlidersHorizontal,
    description: "Order-Eingabe, Marktdaten und Absicherung.",
    keywords: "one-click slippage tape orderbuch tiefe dead-man switch trading order book depth",
    render: () => <TradingSection />,
  },
  {
    id: "risk",
    group: "Handel",
    label: "Risikolimits",
    icon: ShieldCheck,
    description: "Jede Order läuft vor der Signatur im Core durch diese Prüfung.",
    keywords: "risiko limit hebel ordergröße abweichung risk leverage order size deviation",
    render: () => <RiskSection />,
  },
  {
    id: "riskrules",
    group: "Handel",
    label: "Risiko-Regeln",
    icon: Scale,
    description: "Feste Regeln der Risiko-Engine. Verschärfungen gelten sofort, Lockerungen erst ab dem nächsten Handelstag.",
    keywords: "risiko regeln stop tageslimit trades verlustserie hebel handelszeiten tilt checkliste sperre risk rules daily limit loss streak leverage trading hours checklist lock",
    render: () => <RiskRulesSection />,
  },
  {
    id: "stealth",
    group: "Handel",
    label: "Stealth-Stops",
    icon: Shield,
    description: "Lokale Stops mit Notfall-Stop an der Börse, Materialisieren und Wachhalten.",
    keywords: "stealth stop lokal notfall materialisieren schlaf ruhezustand wach preisquelle mark mid last local emergency materialize sleep awake price source",
    render: () => (
      <ProGate what="Stealth-Stops">
        <ProSection />
      </ProGate>
    ),
  },
  {
    id: "hotkeys",
    group: "Handel",
    label: "Hotkeys",
    icon: Keyboard,
    description: "Tastenkürzel frei belegen. Order-Hotkeys sind zunächst aus.",
    keywords: "tastatur kürzel shortcut hotkey keyboard shortcuts keys",
    render: () => <HotkeysSection />,
  },
  {
    id: "appearance",
    group: "Darstellung",
    label: "Design",
    icon: Palette,
    description: "Neun Designs, eigene Akzentfarbe für Logo und App-Icon, Dichte und Farbkonvention.",
    keywords: "design theme farbe akzent logo icon dichte hell dunkel onboarding tour appearance color accent density light dark",
    render: () => <AppearanceSection />,
  },
  {
    id: "layout",
    group: "Darstellung",
    label: "Layout",
    icon: LayoutDashboard,
    description: "Vorlagen und Module der Trade-Seite.",
    keywords: "layout panel vorlage modul favoriten leiste template preset module favorites bar",
    render: () => <LayoutSection />,
  },
  {
    id: "plugins",
    group: "System",
    label: "Plugins",
    icon: Puzzle,
    description: "Eigene Indikatoren und Panels, nur lesend, abgeschottet ohne Netzwerk.",
    keywords: "plugin erweiterung indikator panel sandbox rechte installieren plugins extension indicator permissions install",
    render: () => (
      <ProGate what="Plugins">
        <PluginsSection />
      </ProGate>
    ),
  },
  {
    id: "notifications",
    group: "System",
    label: "Benachrichtigungen",
    icon: Bell,
    description: "Töne und macOS-Mitteilungen.",
    keywords: "ton sound mitteilung benachrichtigung alarm listing notification notifications alert",
    render: () => <NotificationsSection />,
  },
  {
    id: "network",
    group: "System",
    label: "Netzwerk",
    icon: Network,
    description: "Verbindung, Latenz und aktives Netz.",
    keywords: "netz testnet mainnet latenz verbindung dns cloudflare sperre network latency connection blocked",
    render: () => <NetworkSection />,
  },
  {
    id: "cache",
    group: "System",
    label: "Daten und Cache",
    icon: Database,
    description: "Lokal gespeicherte Daten verwalten.",
    keywords: "cache daten kerzen märkte data candles markets storage",
    render: () => <CacheSection />,
  },
  {
    id: "about",
    group: "System",
    label: "Über LTX",
    icon: Info,
    description: "Version, Updates und verwendete Open-Source-Komponenten.",
    keywords: "version über update aktualisieren about open source updates",
    render: () => <AboutSection />,
  },
];

export function SettingsPage() {
  const [sec, setSec] = useState(() => useNav.getState().settingsSection ?? "wallets");
  const want = useNav((s) => s.settingsSection);
  useEffect(() => {
    if (!want) return;
    setSec(want);
    useNav.setState({ settingsSection: null });
  }, [want]);
  const [q, setQ] = useState("");
  const list = useMemo(() => {
    const n = q.trim().toLowerCase();
    return n ? SECTIONS.filter((s) => `${t(s.label)} ${t(s.description)} ${s.keywords} ${s.label} ${s.description}`.toLowerCase().includes(n)) : SECTIONS;
  }, [q]);
  const current = SECTIONS.find((s) => s.id === sec) ?? SECTIONS[0]!;
  const groups = Array.from(new Set(list.map((s) => s.group)));

  return (
    <div className="flex h-full min-h-0">
      <nav className="flex w-60 shrink-0 flex-col gap-3 bg-panel p-3 hairline-r" aria-label={t("Einstellungen")}>
        <div className="flex h-8 items-center gap-2 rounded-full border border-hairline bg-base px-3 focus-within:border-accent">
          <Search size={13} strokeWidth={1.75} className="text-muted" />
          <input
            value={q}
            onChange={(e) => setQ(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && list[0] && setSec(list[0].id)}
            placeholder={t("Einstellungen suchen")}
            className="min-w-0 flex-1 bg-transparent text-data outline-none placeholder:text-muted"
          />
        </div>
        {groups.map((g) => (
          <div key={g} className="flex flex-col gap-0.5">
            <span className="px-3 pb-1 text-[10px] font-semibold uppercase tracking-wider text-muted">{t(g)}</span>
            {list
              .filter((s) => s.group === g)
              .map((s) => (
                <button
                  key={s.id}
                  onClick={() => setSec(s.id)}
                  aria-current={sec === s.id ? "page" : undefined}
                  className={`flex h-8 items-center gap-2.5 whitespace-nowrap rounded-control px-3 text-left text-nav ${
                    sec === s.id ? "bg-hover text-primary" : "text-secondary hover:text-primary"
                  }`}
                >
                  <s.icon size={15} strokeWidth={1.75} className={sec === s.id ? "text-accent" : ""} />
                  {t(s.label)}
                </button>
              ))}
          </div>
        ))}
        {list.length === 0 && <span className="px-3 text-label text-muted">{t("Nichts gefunden")}</span>}
      </nav>
      <div className="min-h-0 flex-1 overflow-y-auto px-8 py-6">
        <div className="mx-auto max-w-3xl" key={current.id}>
          <SectionHeader icon={current.icon} title={t(current.label)} description={t(current.description)} />
          {current.render()}
        </div>
      </div>
    </div>
  );
}
