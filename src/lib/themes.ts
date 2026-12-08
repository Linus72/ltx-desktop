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

export type Surface = "flat" | "cards" | "glass";

type SurfaceToken = "panel" | "elevated" | "hover" | "hairline" | "strong";

export interface ThemeStyle {
  surface: Surface;
  font: string;
  mono: string;
  tracking: string;
  features: string;
  radius: [control: number, panel: number];
  gap: number;
  pill: boolean;
  sizes: [label: number, data: number, input: number, nav: number] | null;
  ambient: string | null;
  translucent: Partial<Record<SurfaceToken, string>> | null;
}

export interface ThemeDef {
  id: string;
  name: string;
  hint: string;
  light: boolean;
  isNew?: boolean;
  p: Palette;
  style?: Partial<ThemeStyle>;
}

const INTER = '"Inter Variable", -apple-system, BlinkMacSystemFont, sans-serif';
const SF_PRO = '-apple-system, BlinkMacSystemFont, "SF Pro Text", "SF Pro", system-ui, sans-serif';
const SF_MONO = 'ui-monospace, "SF Mono", SFMono-Regular, Menlo, monospace';
const JB_MONO = '"JetBrains Mono Variable", ui-monospace, SFMono-Regular, Menlo, monospace';

const FLAT: ThemeStyle = {
  surface: "flat",
  font: INTER,
  mono: JB_MONO,
  tracking: "-0.03em",
  features: "normal",
  radius: [4, 6],
  gap: 1,
  pill: false,
  sizes: null,
  ambient: null,
  translucent: null,
};

const DARK_GLASS_AMBIENT = [
  "radial-gradient(70% 60% at 6% -12%, rgb(64 104 255 / 0.16), transparent 70%)",
  "radial-gradient(55% 55% at 104% 38%, rgb(150 84 255 / 0.10), transparent 70%)",
  "radial-gradient(60% 50% at 38% 118%, rgb(0 196 178 / 0.08), transparent 70%)",
  "#000000",
].join(", ");

const LIGHT_GLASS_AMBIENT = [
  "radial-gradient(70% 60% at 4% -12%, rgb(118 160 255 / 0.45), transparent 70%)",
  "radial-gradient(55% 60% at 104% 32%, rgb(255 164 204 / 0.34), transparent 70%)",
  "radial-gradient(60% 55% at 42% 118%, rgb(104 224 204 / 0.34), transparent 70%)",
  "#EDF0F5",
].join(", ");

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
    id: "glas",
    name: "Glas",
    hint: "Schwarzes Liquid Glass mit SF Pro. Schwebende Flächen, weiche Kanten.",
    light: false,
    isNew: true,
    p: {
      base: "#000000", panel: "#0B0B0D", elevated: "#1C1C1E", hover: "#232326", hairline: "#1A1A1D", strong: "#2C2C2E",
      primary: "#FFFFFF", secondary: "#A1A1A6", muted: "#8E8E93", accent: "#FFFFFF", accentOn: "#000000",
      long: "#30D158", short: "#FF453A", warning: "#FF9F0A", info: "#0A84FF",
    },
    style: {
      surface: "glass",
      font: SF_PRO,
      mono: SF_PRO,
      tracking: "0em",
      radius: [10, 16],
      gap: 8,
      pill: true,
      ambient: DARK_GLASS_AMBIENT,
      translucent: {
        panel: "rgb(255 255 255 / 0.035)",
        elevated: "rgb(255 255 255 / 0.07)",
        hover: "rgb(255 255 255 / 0.09)",
        hairline: "rgb(255 255 255 / 0.08)",
        strong: "rgb(255 255 255 / 0.16)",
      },
    },
  },
  {
    id: "glas-hell",
    name: "Glas Hell",
    hint: "Helles Liquid Glass mit SF Pro für Tageslicht.",
    light: true,
    isNew: true,
    p: {
      base: "#EDF0F5", panel: "#FFFFFF", elevated: "#F7F8FA", hover: "#ECEEF2", hairline: "#E3E6EB", strong: "#CDD2DA",
      primary: "#0B0B0F", secondary: "#4B4B52", muted: "#6E6E76", accent: "#111114", accentOn: "#FFFFFF",
      long: "#0A9F62", short: "#D93549", warning: "#B86E00", info: "#0066DD", onTrade: "#FFFFFF",
    },
    style: {
      surface: "glass",
      font: SF_PRO,
      mono: SF_PRO,
      tracking: "0em",
      radius: [10, 16],
      gap: 8,
      pill: true,
      ambient: LIGHT_GLASS_AMBIENT,
      translucent: {
        panel: "rgb(255 255 255 / 0.5)",
        elevated: "rgb(255 255 255 / 0.72)",
        hover: "rgb(0 0 0 / 0.05)",
        hairline: "rgb(0 0 0 / 0.07)",
        strong: "rgb(0 0 0 / 0.14)",
      },
    },
  },
  {
    id: "broker",
    name: "Broker",
    hint: "Neobroker-Terminal: Schwarz-Weiß, große Zahlen, runde Karten und Pillen-Buttons.",
    light: false,
    isNew: true,
    p: {
      base: "#000000", panel: "#0C0C0C", elevated: "#171717", hover: "#1F1F1F", hairline: "#1C1C1C", strong: "#2E2E2E",
      primary: "#FFFFFF", secondary: "#A3A3A3", muted: "#7C7C7C", accent: "#FFFFFF", accentOn: "#000000",
      long: "#1FC16B", short: "#FF4D4F", warning: "#F5A524", info: "#5B8DEF",
    },
    style: {
      surface: "cards",
      mono: INTER,
      tracking: "0em",
      features: '"cv11", "ss01"',
      radius: [8, 14],
      gap: 6,
      pill: true,
      sizes: [12, 13, 14, 15],
    },
  },
  {
    id: "bernstein",
    name: "Bernstein",
    hint: "Klassisches Terminal: Bernstein auf Schwarz, SF Mono, kantig und dicht.",
    light: false,
    isNew: true,
    p: {
      base: "#050403", panel: "#0A0806", elevated: "#14100B", hover: "#1C160F", hairline: "#221B12", strong: "#3A2E1E",
      primary: "#F4E9D8", secondary: "#C2AA86", muted: "#8F7A5C", accent: "#FFA028", accentOn: "#0A0806",
      long: "#3DDC84", short: "#FF5A4E", warning: "#FFC400", info: "#5AC8FA",
    },
    style: {
      font: SF_MONO,
      mono: SF_MONO,
      tracking: "-0.02em",
      radius: [0, 0],
      sizes: [11, 12, 13, 13],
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

export function styleOf(t: ThemeDef): ThemeStyle {
  return { ...FLAT, ...t.style };
}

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

export interface LivePalette extends Palette {
  chart: string;
  font: string;
  mono: string;
}

export const live: LivePalette = { ...THEMES[0]!.p, chart: THEMES[0]!.p.panel, font: INTER, mono: JB_MONO };

interface AppearanceState extends Appearance {
  rev: number;
  light: boolean;
}

export const useAppearance = create<AppearanceState>(() => ({ theme: "glas", density: "kompakt", upRed: false, accent: null, rev: 0, light: false }));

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

const SIZE_VARS = ["label", "data", "input", "nav"] as const;

export function themeById(id: string): ThemeDef {
  return THEMES.find((t) => t.id === id) ?? THEMES[0]!;
}

function applyStyle(root: HTMLElement, st: ThemeStyle) {
  const set = (name: string, value: string | null) => root.style.setProperty(name, value ?? "");
  const spaced = st.surface !== "flat";
  set("--font-sans", st.font);
  set("--font-mono", st.mono);
  set("--tnum-tracking", st.tracking);
  set("--font-features", st.features);
  set("--radius-control", `${st.radius[0]}px`);
  set("--radius-panel", `${st.radius[1]}px`);
  set("--panel-gap", `${st.gap}px`);
  set("--desk-pad", spaced ? `${st.gap}px` : null);
  set("--desk-bg", spaced ? "transparent" : null);
  set("--ambient", st.ambient);
  SIZE_VARS.forEach((k, i) => {
    const px = st.sizes?.[i];
    set(`--text-${k}`, px ? `${px}px` : null);
    set(`--text-${k}--line-height`, px ? `${Math.round(px * 1.3)}px` : null);
  });
  root.dataset.surface = st.surface;
  if (st.pill) root.dataset.pill = "";
  else delete root.dataset.pill;
}

export function applyAppearance(a: Appearance) {
  const t = themeById(a.theme);
  const st = styleOf(t);
  const p: Palette = { onTrade: t.light ? "#FFFFFF" : "#0B0D0F", ...t.p };
  if (a.upRed) {
    [p.long, p.short] = [p.short, p.long];
  }
  if (isHex(a.accent)) {
    p.accent = a.accent.toUpperCase();
    p.accentOn = onAccent(p.accent);
  }
  const root = document.documentElement;
  const css: Palette = { ...p, ...st.translucent };
  for (const [k, v] of VARS) root.style.setProperty(v, css[k] ?? "");
  applyStyle(root, st);
  root.dataset.density = a.density === "komfort" ? "komfort" : "kompakt";
  root.dataset.theme = t.id;
  root.dataset.tone = t.light ? "light" : "dark";
  root.style.colorScheme = t.light ? "light" : "dark";
  Object.assign(live, p, { chart: st.surface === "glass" ? "rgba(0, 0, 0, 0)" : p.panel, font: st.font, mono: st.mono });
  useAppearance.setState((s) => ({ ...a, light: t.light, rev: s.rev + 1 }));
}
