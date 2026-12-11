import {
  ArrowDownToLine,
  ArrowLeftRight,
  Bell,
  CandlestickChart,
  ChevronDown,
  Coins,
  Landmark,
  Layers,
  LayoutGrid,
  ListOrdered,
  Palette,
  Percent,
  PieChart,
  Radar,
  Split,
  Search,
  Settings,
  type LucideIcon,
  ShieldCheck,
  CalendarClock,
  Gauge,
  ChartColumn,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { LogoFull } from "../components/Logo";
import { useFullscreen } from "../lib/viewport";
import { AccentPicker } from "../components/settings/ThemePicker";
import { THEMES, useAppearance } from "../lib/themes";
import { useNav, type PageId } from "../stores/nav";
import { useSettings } from "../stores/settings";
import { useConnection } from "../stores/connection";
import { useAlerts } from "../stores/alerts";
import { useAccount } from "../stores/account";
import { AccountSwitcher } from "./AccountSwitcher";
import { runAction } from "./hotkeys";
import { t } from "../lib/i18n";

export const PAGE_ICONS: Record<PageId, LucideIcon> = {
  markets: LayoutGrid,
  screener: Radar,
  algo: Split,
  kalender: CalendarClock,
  outcomes: Gauge,
  auswertung: ChartColumn,
  perps: CandlestickChart,
  spot: Coins,
  portfolio: PieChart,
  orders: ListOrdered,
  funding: Percent,
  transfer: ArrowLeftRight,
  vaults: Landmark,
  staking: Layers,
  alerts: Bell,
  risiko: ShieldCheck,
  settings: Settings,
};

const PRIMARY: { id: PageId; label: string }[] = [
  { id: "markets", label: "Markets" },
  { id: "perps", label: "Perps" },
  { id: "spot", label: "Spot" },
  { id: "portfolio", label: "Portfolio" },
  { id: "orders", label: "Orders" },
];

const MORE: { id: PageId; label: string; hint: string }[] = [
  { id: "screener", label: "Screener", hint: "Alle Märkte mit Filtern, relativem Volumen und Alarmen" },
  { id: "algo", label: "Algo & Paare", hint: "Lokales TWAP, Iceberg, Pair- und Carry-Ticket" },
  { id: "kalender", label: "Termine & Sitzungen", hint: "Terminkalender, Nachrichtensperre und HIP-3-Handelszeiten" },
  { id: "outcomes", label: "Outcomes", hint: "Outcome-Märkte mit Fälligkeit und Wahrscheinlichkeit, nur lesend" },
  { id: "auswertung", label: "Auswertung", hint: "Ausführungsbericht, Portfolio-Korrelation und Steuer-Export" },
  { id: "funding", label: "Funding", hint: "Raten aller Perps, Venue-Vergleich, Verlauf" },
  { id: "transfer", label: "Transfer", hint: "Perp ⇄ Spot, Ein- und Auszahlung" },
  { id: "vaults", label: "Vaults", hint: "In Strategien anderer Trader investieren" },
  { id: "staking", label: "Staking", hint: "HYPE delegieren und Rewards verdienen" },
  { id: "alerts", label: "Preisalarme", hint: "Lokale Alarme mit macOS-Benachrichtigung" },
  { id: "risiko", label: "Risiko & Journal", hint: "Regeln, Sperren, Checkliste und Auswertung deiner Trades" },
];

function useClickOutside(open: boolean, close: () => void) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && close();
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, [open, close]);
  return ref;
}

function NavLink({ active, onClick, children }: { active: boolean; onClick: () => void; children: React.ReactNode }) {
  return (
    <button
      onClick={onClick}
      aria-current={active ? "page" : undefined}
      className={`relative flex h-10 items-center gap-1 px-2.5 text-nav transition-colors ${
        active ? "font-medium text-primary" : "text-secondary hover:text-primary"
      }`}
    >
      {children}
      <span
        className={`absolute inset-x-2.5 bottom-0 h-[2px] rounded-full bg-accent transition-opacity ${active ? "opacity-100" : "opacity-0"}`}
      />
    </button>
  );
}

function MoreMenu() {
  const page = useNav((s) => s.page);
  const go = useNav((s) => s.go);
  const [open, setOpen] = useState(false);
  const ref = useClickOutside(open, () => setOpen(false));
  const current = MORE.find((m) => m.id === page);
  return (
    <div ref={ref} className="relative">
      <NavLink active={Boolean(current)} onClick={() => setOpen((o) => !o)}>
        {current ? t(current.label) : t("Mehr")}
        <ChevronDown size={14} strokeWidth={1.75} className={`text-muted transition-transform ${open ? "rotate-180" : ""}`} />
      </NavLink>
      {open && (
        <div className="absolute left-0 top-10 z-50 flex w-80 flex-col gap-0.5 rounded-panel border border-strong bg-elevated p-1.5 fade-in">
          {MORE.map((m) => {
            const Icon = PAGE_ICONS[m.id];
            return (
              <button
                key={m.id}
                onClick={() => {
                  go(m.id);
                  setOpen(false);
                }}
                className={`flex items-center gap-3 rounded-control px-2.5 py-2 text-left hover:bg-hover ${page === m.id ? "bg-hover" : ""}`}
              >
                <span className="flex size-8 shrink-0 items-center justify-center rounded-control bg-panel text-accent">
                  <Icon size={16} strokeWidth={1.75} />
                </span>
                <span className="flex flex-col">
                  <span className="text-data font-medium text-primary">{t(m.label)}</span>
                  <span className="text-label text-muted">{t(m.hint)}</span>
                </span>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}

function IconButton({ label, onClick, children, active, badge }: { label: string; onClick: () => void; children: React.ReactNode; active?: boolean; badge?: number }) {
  return (
    <button
      onClick={onClick}
      aria-label={label}
      title={label}
      className={`relative flex size-8 items-center justify-center rounded-control hover:bg-hover ${active ? "text-primary" : "text-secondary hover:text-primary"}`}
    >
      {children}
      {badge != null && badge > 0 && (
        <span className="absolute right-0.5 top-0.5 flex h-3.5 min-w-3.5 items-center justify-center rounded-full bg-accent px-1 text-[9px] font-bold leading-none text-accent-on">
          {badge}
        </span>
      )}
    </button>
  );
}

function ThemeQuickSwitch() {
  const [open, setOpen] = useState(false);
  const ref = useClickOutside(open, () => setOpen(false));
  const theme = useAppearance((s) => s.theme);
  const save = useSettings((s) => s.save);
  return (
    <div ref={ref} className="relative">
      <IconButton label={t("Design und Akzentfarbe")} onClick={() => setOpen((o) => !o)} active={open}>
        <Palette size={16} strokeWidth={1.75} />
      </IconButton>
      {open && (
        <div className="absolute right-0 top-9 z-50 flex w-64 flex-col gap-0.5 rounded-panel border border-strong bg-elevated p-1.5 fade-in">
          <span className="px-2 pb-1 pt-0.5 text-label text-muted">{t("Design")}</span>
          {THEMES.map((th) => (
            <button
              key={th.id}
              onClick={() => void save({ theme: th.id })}
              className={`flex h-8 items-center gap-2 rounded-control px-2 text-data hover:bg-hover ${theme === th.id ? "text-primary" : "text-secondary"}`}
            >
              <span className="flex overflow-hidden rounded-full border border-strong">
                <span className="size-3" style={{ background: th.p.base }} />
                <span className="size-3" style={{ background: th.p.accent }} />
                <span className="size-3" style={{ background: th.p.long }} />
              </span>
              <span className="flex-1 text-left">{t(th.name)}</span>
              {theme === th.id && <span className="size-1.5 rounded-full bg-accent" />}
            </button>
          ))}
          <div className="mx-1 my-1 h-px bg-hairline" />
          <div className="px-2 pb-1">
            <span className="mb-1.5 block text-label text-muted">{t("Akzentfarbe")}</span>
            <AccentPicker compact />
          </div>
        </div>
      )}
    </div>
  );
}

function NetworkPill() {
  const net = useConnection((s) => s.network);
  const status = useConnection((s) => s.status);
  const stale = useConnection((s) => s.stale);
  const dot = status === "connected" && !stale ? "bg-long" : status === "connecting" || stale ? "bg-warning" : "bg-short";
  const main = net === "mainnet";
  return (
    <span
      title={main ? t("Mainnet: echtes Geld") : t("Testnet: Testgeld")}
      className={`flex h-6 items-center gap-1.5 rounded-full border px-2 text-label font-medium ${
        main ? "border-warning/50 text-warning" : "border-info/40 text-info"
      }`}
    >
      <span className={`size-1.5 rounded-full ${dot}`} />
      {main ? "Mainnet" : "Testnet"}
    </span>
  );
}

export function TopNav() {
  const page = useNav((s) => s.page);
  const go = useNav((s) => s.go);
  const activeAlerts = useAlerts((s) => s.list.filter((a) => a.active).length);
  const hasAccount = useAccount((s) => Boolean(s.snap.active));
  const fullscreen = useFullscreen();
  return (
    <header data-tauri-drag-region className={`ltx-bar flex h-10 shrink-0 items-center bg-panel pr-2 hairline-b ${fullscreen ? "pl-3" : "pl-[80px]"}`}>
      <button onClick={() => go("perps")} aria-label="LTX" className="mr-4 flex shrink-0 items-center">
        <LogoFull height={20} />
      </button>
      <nav className="flex h-10 items-stretch" data-tour="nav">
        {PRIMARY.map((p) => (
          <NavLink key={p.id} active={page === p.id} onClick={() => go(p.id)}>
            {p.label}
          </NavLink>
        ))}
        <MoreMenu />
      </nav>
      <div className="h-full flex-1" data-tauri-drag-region />
      <div className="flex items-center gap-1.5">
        <button
          onClick={() => runAction("palette")}
          data-tour="palette"
          className="flex h-7 w-48 items-center gap-2 whitespace-nowrap rounded-full border border-hairline bg-base px-3 text-label text-muted transition-colors hover:border-strong hover:text-secondary"
        >
          <Search size={13} strokeWidth={1.75} className="shrink-0" />
          <span className="flex-1 truncate text-left">{t("Suchen")}</span>
          <kbd className="rounded bg-hover px-1.5 py-px text-[10px] text-secondary">⌘K</kbd>
        </button>
        <NetworkPill />
        {hasAccount && (
          <button
            onClick={() => go("transfer")}
            className="flex h-7 items-center gap-1.5 rounded-full border border-accent/50 px-3 text-data font-medium text-accent transition-colors hover:bg-accent hover:text-accent-on"
          >
            <ArrowDownToLine size={14} strokeWidth={2} /> {t("Einzahlen")}
          </button>
        )}
        <div data-tour="account">
          <AccountSwitcher />
        </div>
        <span className="mx-0.5 h-5 w-px bg-hairline" />
        <IconButton label={t("Preisalarme")} onClick={() => go("alerts")} active={page === "alerts"} badge={activeAlerts}>
          <Bell size={16} strokeWidth={1.75} />
        </IconButton>
        <ThemeQuickSwitch />
        <IconButton label={t("Einstellungen")} onClick={() => go("settings")} active={page === "settings"}>
          <Settings size={16} strokeWidth={1.75} />
        </IconButton>
      </div>
    </header>
  );
}
