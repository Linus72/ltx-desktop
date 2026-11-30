import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";

export type Lang = "de" | "en";

const modules = import.meta.glob<Record<string, string>>("../locales/en/*.json", { eager: true, import: "default" });
const EN: Record<string, string> = Object.assign({}, ...Object.values(modules));

export function systemLang(): Lang {
  const l = (navigator.languages?.[0] ?? navigator.language ?? "en").toLowerCase();
  return l.startsWith("de") ? "de" : "en";
}

export const useLang = create<{ lang: Lang }>(() => ({ lang: systemLang() }));

export function resolveLang(pref: string | null | undefined): Lang {
  return pref === "de" || pref === "en" ? pref : systemLang();
}

export function setLang(lang: Lang) {
  document.documentElement.lang = lang;
  void invoke("set_language", { lang }).catch(() => {});
  if (useLang.getState().lang !== lang) useLang.setState({ lang });
}

export function t(key: string, vars?: Record<string, string | number>): string {
  const cut = key.indexOf("||");
  const de = cut >= 0 ? key.slice(0, cut) : key;
  let s = useLang.getState().lang === "en" ? (EN[key] ?? EN[de] ?? de) : de;
  if (vars) s = s.replace(/\{(\w+)\}/g, (m, k: string) => (k in vars ? String(vars[k]) : m));
  return s;
}

export function locale(): string {
  return useLang.getState().lang === "en" ? "en-US" : "de-DE";
}
