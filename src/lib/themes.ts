import { create } from "zustand";

export interface Palette {
  base: string;
  panel: string;
  elevated: string;
  hover: string;
  hairline: string;
  strong: string;
  primary: string;
  secondary: string;
  muted: string;
  accent: string;
  accentOn: string;
  long: string;
  short: string;
  warning: string;
  info: string;
  onTrade?: string;
}

export interface ThemeDef {
  id: string;
  name: string;
  hint: string;
  light: boolean;
  p: Palette;
}

export const THEMES: ThemeDef[] = [
  {
    id: "ltx",
    name: "LTX",
    hint: "Lime auf Tiefschwarz. Das Original.",
    light: false,
    p: {
      base: "#0B0D0F", panel: "#111417", elevated: "#171B1F", hover: "#1D2227", hairline: "#1F2429", strong: "#2A3037",
      primary: "#F5F6F2", secondary: "#A3A9B1", muted: "#8B929B", accent: "#C8FF2E", accentOn: "#0B0D0F",
      long: "#25C38A", short: "#F0465A", warning: "#F5A524", info: "#5B8DEF",
    },
  },
  {
    id: "nacht",
    name: "Nacht",
    hint: "Tiefes Marineblau, ruhig und klassisch.",
    light: false,
    p: {
      base: "#0A1020", panel: "#0F172A", elevated: "#152038", hover: "#1B2846", hairline: "#1C2842", strong: "#2A3A5C",
      primary: "#EEF2FF", secondary: "#A7B1CC", muted: "#8792AF", accent: "#6FA3FF", accentOn: "#0A1020",
      long: "#2EBD85", short: "#F6465D", warning: "#F5A524", info: "#8FB6FF",
    },
  },
  {
    id: "graphit",
    name: "Graphit",
    hint: "Neutrales Grau mit Türkis. Maximal nüchtern.",
    light: false,
    p: {
      base: "#0D0E10", panel: "#141519", elevated: "#1B1D22", hover: "#23262C", hairline: "#23262C", strong: "#33373F",
      primary: "#F2F3F5", secondary: "#A2A7B0", muted: "#878C96", accent: "#18E0C8", accentOn: "#081211",
      long: "#20B26C", short: "#EF454A", warning: "#F7A600", info: "#4C93FF",
    },
  },
  {
    id: "oled",
    name: "OLED",
    hint: "Reines Schwarz, maximaler Kontrast.",
    light: false,
    p: {
      base: "#000000", panel: "#060708", elevated: "#0E1012", hover: "#16191C", hairline: "#16191C", strong: "#262A30",
      primary: "#FFFFFF", secondary: "#A8AEB6", muted: "#8B929B", accent: "#C8FF2E", accentOn: "#000000",
      long: "#00D68F", short: "#FF3B5C", warning: "#FFB020", info: "#4C8DFF",
    },
  },
  {
    id: "hell",
    name: "Hell",
    hint: "Für helle Räume und Tageslicht.",
    light: true,
    p: {
      base: "#EEF0F3", panel: "#FFFFFF", elevated: "#F6F7F9", hover: "#ECEEF2", hairline: "#E2E5EA", strong: "#C9CED6",
      primary: "#0E1116", secondary: "#4A5260", muted: "#6B7380", accent: "#5E8C00", accentOn: "#FFFFFF",
      long: "#0A9F62", short: "#D93549", warning: "#B86E00", info: "#2F62E0", onTrade: "#FFFFFF",
    },
  },
];

export interface Appearance {
  theme: string;
  density: string;
  upRed: boolean;
  accent?: string | null;
}

export const ACCENTS: { name: string; hex: string }[] = [
  { name: "Lime", hex: "#C8FF2E" },
  { name: "Mint", hex: "#34E3A4" },
  { name: "Türkis", hex: "#18E0C8" },
  { name: "Cyan", hex: "#38BDF8" },
  { name: "Blau", hex: "#6FA3FF" },
  { name: "Violett", hex: "#A78BFA" },
  { name: "Magenta", hex: "#F472B6" },
  { name: "Orange", hex: "#FF8A3D" },
  { name: "Gold", hex: "#FACC15" },
  { name: "Weiß", hex: "#F5F6F2" },
];

function luminance(hex: string): number {
  const h = hex.replace("#", "");
  const ch = (i: number) => {
    const v = parseInt(h.slice(i, i + 2), 16) / 255;
    return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * ch(0) + 0.7152 * ch(2) + 0.0722 * ch(4);
}

export function onAccent(hex: string): string {
  return luminance(hex) > 0.35 ? "#0B0D0F" : "#FFFFFF";
}

export const isHex = (s: string | null | undefined): s is string => !!s && /^#[0-9a-fA-F]{6}$/.test(s);

export const live: Palette = { ...THEMES[0]!.p };

interface AppearanceState extends Appearance {
  rev: number;
  light: boolean;
}

export const useAppearance = create<AppearanceState>(() => ({ theme: "ltx", density: "kompakt", upRed: false, accent: null, rev: 0, light: false }));

const VARS: [keyof Palette, string][] = [
  ["base", "--color-base"],
  ["panel", "--color-panel"],
  ["elevated", "--color-elevated"],
  ["hover", "--color-hover"],
  ["hairline", "--color-hairline"],
  ["strong", "--color-strong"],
  ["primary", "--color-primary"],
  ["secondary", "--color-secondary"],
  ["muted", "--color-muted"],
  ["accent", "--color-accent"],
  ["accentOn", "--color-accent-on"],
  ["long", "--color-long"],
  ["short", "--color-short"],
  ["warning", "--color-warning"],
  ["info", "--color-info"],
  ["onTrade", "--color-on-trade"],
];

export function themeById(id: string): ThemeDef {
  return THEMES.find((t) => t.id === id) ?? THEMES[0]!;
}

export function applyAppearance(a: Appearance) {
  const t = themeById(a.theme);
  const p: Palette = { onTrade: t.light ? "#FFFFFF" : "#0B0D0F", ...t.p };
  if (a.upRed) {
    [p.long, p.short] = [p.short, p.long];
  }
  if (isHex(a.accent)) {
    p.accent = a.accent.toUpperCase();
    p.accentOn = onAccent(p.accent);
  }
  const root = document.documentElement;
  for (const [k, v] of VARS) root.style.setProperty(v, p[k] ?? "");
  root.dataset.density = a.density === "komfort" ? "komfort" : "kompakt";
  root.dataset.theme = t.id;
  root.style.colorScheme = t.light ? "light" : "dark";
  Object.assign(live, p);
  useAppearance.setState((s) => ({ ...a, light: t.light, rev: s.rev + 1 }));
}
