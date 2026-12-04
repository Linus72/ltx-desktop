import { useEffect, useLayoutEffect, useState } from "react";
import { create } from "zustand";
import { ArrowLeft, ArrowRight, X } from "lucide-react";
import { useNav } from "../stores/nav";
import { t } from "../lib/i18n";

interface TourStep {
  target: string;
  title: string;
  body: string;
}

const STEPS: TourStep[] = [
  { target: "nav", title: "Navigation", body: "Alle Bereiche auf einen Blick: Märkte, Perps, Spot, Portfolio, Orders, Funding, Transfers, Vaults, Staking und Alarme." },
  { target: "palette", title: "Befehlspalette ⌘K", body: "Der schnellste Weg zu jedem Symbol, jeder Seite und Aktion. Einfach ⌘K drücken und lostippen." },
  { target: "ticker", title: "Favoriten-Leiste", body: "Deine Favoriten mit Live-Kurs. Ein Klick öffnet den Markt. Sterne setzt du in der Symbol-Auswahl." },
  { target: "symbol", title: "Markt wählen", body: "Alle Perps aller DEXs und alle Spot-Paare mit Suche, Kategorien, Favoriten und NEW-Badge für frische Listings." },
  { target: "chart", title: "Chart-Trading", body: "Intervalle, Indikatoren und Zeichenwerkzeuge. ⌥-Klick übernimmt einen Preis ins Order-Panel, Orderlinien lassen sich mit der Maus verschieben." },
  { target: "book", title: "Orderbuch und Trades", body: "Tiefe mit Gruppierung und Spread, dazu das Tape mit Größenfilter und CVD. Ein Klick ins Buch übernimmt den Preis." },
  { target: "order-panel", title: "Order-Panel", body: "Market, Limit, Trigger, Scale und TWAP. LTX rundet nach den Börsenregeln und zeigt Margin, Liquidationspreis und Gebühr, bevor du sendest." },
  { target: "positions", title: "Positionen und Orders", body: "In jeder Zeile: TP/SL setzen, Margin anpassen, umkehren oder schließen, sofort oder mit Optionen." },
  { target: "layout", title: "Dein Layout", body: "Vorlagen wie Profi oder Scalper, Module ein- und ausblenden, Order-Panel links oder rechts. Panels lassen sich an den Kanten ziehen." },
  { target: "account", title: "Konto", body: "Hier wechselst du Konten und Sub-Accounts und siehst deinen Kontowert. Neue Wallets verbindest du in den Einstellungen." },
];

interface TourState {
  active: boolean;
  step: number;
  start: () => void;
  stop: () => void;
  go: (n: number) => void;
}

export const useTour = create<TourState>((set) => ({
  active: false,
  step: 0,
  start: () => {
    useNav.getState().go("perps");
    set({ active: true, step: 0 });
  },
  stop: () => set({ active: false }),
  go: (step) => set({ step }),
}));

export function Tour() {
  const { active, step, stop, go } = useTour();
  const [rect, setRect] = useState<DOMRect | null>(null);
  const s = STEPS[step];

  useLayoutEffect(() => {
    if (!active || !s) return;
    let raf = 0;
    const measure = () => {
      const el = document.querySelector(`[data-tour="${s.target}"]`);
      setRect(el ? el.getBoundingClientRect() : null);
      raf = requestAnimationFrame(measure);
    };
    measure();
    return () => cancelAnimationFrame(raf);
  }, [active, s]);

  useEffect(() => {
    if (!active) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") stop();
      if (e.key === "ArrowRight") go(Math.min(STEPS.length - 1, step + 1));
      if (e.key === "ArrowLeft") go(Math.max(0, step - 1));
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [active, step, stop, go]);

  if (!active || !s) return null;
  const pad = 6;
  const r = rect ?? new DOMRect(window.innerWidth / 2 - 150, window.innerHeight / 2 - 60, 300, 120);
  const below = r.bottom + 220 < window.innerHeight;
  const cardLeft = Math.min(Math.max(12, r.left), window.innerWidth - 372);
  const cardTop = below ? r.bottom + pad + 10 : Math.max(12, r.top - pad - 10 - 190);
  const last = step === STEPS.length - 1;

  return (
    <div className="fixed inset-0 z-[300]" role="dialog" aria-label={t("Geführte Tour")}>
      <div
        className="pointer-events-none absolute rounded-panel border border-accent transition-all duration-300"
        style={{
          left: r.left - pad,
          top: r.top - pad,
          width: r.width + pad * 2,
          height: r.height + pad * 2,
          boxShadow: "0 0 0 9999px color-mix(in srgb, var(--color-base) 78%, transparent), 0 0 24px color-mix(in srgb, var(--color-accent) 45%, transparent)",
        }}
      />
      <div
        className="absolute flex w-[360px] flex-col gap-2 rounded-panel border border-strong bg-elevated p-4 transition-all duration-300 fade-in"
        style={{ left: cardLeft, top: cardTop }}
        key={step}
      >
        <div className="flex items-center justify-between">
          <span className="text-label tnum text-accent">
            {step + 1} / {STEPS.length}
          </span>
          <button onClick={stop} aria-label={t("Tour beenden")} className="text-muted hover:text-primary">
            <X size={14} />
          </button>
        </div>
        <span className="text-nav font-semibold text-primary">{t(s.title)}</span>
        <p className="text-data leading-5 text-secondary">{t(s.body)}</p>
        <div className="mt-1 flex items-center gap-1">
          {STEPS.map((_, i) => (
            <span key={i} className={`h-1 flex-1 rounded-full ${i <= step ? "bg-accent" : "bg-strong"}`} />
          ))}
        </div>
        <div className="mt-1 flex justify-between">
          <button
            onClick={() => go(Math.max(0, step - 1))}
            disabled={step === 0}
            className="flex h-7 items-center gap-1 rounded-control px-2 text-data text-secondary hover:text-primary disabled:opacity-30"
          >
            <ArrowLeft size={14} /> {t("Zurück")}
          </button>
          <button
            onClick={() => (last ? stop() : go(step + 1))}
            autoFocus
            className="flex h-7 items-center gap-1 rounded-control bg-accent px-3 text-data font-medium text-accent-on"
          >
            {last ? t("Loslegen") : t("Weiter")} {!last && <ArrowRight size={14} />}
          </button>
        </div>
      </div>
    </div>
  );
}
