import { create } from "zustand";

export type PageId =
  | "markets"
  | "screener"
  | "algo"
  | "kalender"
  | "outcomes"
  | "auswertung"
  | "perps"
  | "spot"
  | "portfolio"
  | "orders"
  | "funding"
  | "transfer"
  | "vaults"
  | "staking"
  | "alerts"
  | "risiko"
  | "settings";

export const PAGES: { id: PageId; label: string; inNav: boolean }[] = [
  { id: "markets", label: "Markets", inNav: true },
  { id: "screener", label: "Screener", inNav: true },
  { id: "algo", label: "Algo & Paare", inNav: true },
  { id: "kalender", label: "Termine & Sitzungen", inNav: true },
  { id: "outcomes", label: "Outcomes", inNav: true },
  { id: "auswertung", label: "Auswertung", inNav: true },
  { id: "perps", label: "Perps", inNav: true },
  { id: "spot", label: "Spot", inNav: true },
  { id: "portfolio", label: "Portfolio", inNav: true },
  { id: "orders", label: "Orders", inNav: true },
  { id: "funding", label: "Funding", inNav: true },
  { id: "transfer", label: "Transfer", inNav: true },
  { id: "vaults", label: "Vaults", inNav: true },
  { id: "staking", label: "Staking", inNav: true },
  { id: "alerts", label: "Alerts", inNav: true },
  { id: "risiko", label: "Risiko & Journal", inNav: true },
  { id: "settings", label: "Settings", inNav: false },
];

interface NavState {
  page: PageId;
  settingsSection: string | null;
  go: (page: PageId) => void;
  goSettings: (section: string) => void;
}

export const useNav = create<NavState>((set) => ({
  page: "perps",
  settingsSection: null,
  go: (page) => set({ page }),
  goSettings: (section) => set({ page: "settings", settingsSection: section }),
}));
