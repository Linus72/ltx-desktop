import { memo } from "react";
import { create } from "zustand";

interface IconState {
  icons: Record<string, string> | null;
}

const useIcons = create<IconState>(() => ({ icons: null }));
let loading = false;

function ensureLoaded() {
  if (loading) return;
  loading = true;
  void import("virtual:coin-icons").then((m) => useIcons.setState({ icons: m.default }));
}

function resolveKey(symbol: string, icons: Record<string, string>): string | null {
  const s = symbol.includes(":") ? symbol.split(":").pop()! : symbol;
  const candidates = [s, s.toUpperCase()];
  if (/^k[A-Z]/.test(s)) candidates.push(s.slice(1));
  if (/^U[A-Z]{2,}/.test(s)) candidates.push(s.slice(1));
  if (s.endsWith("0")) candidates.push(s.slice(0, -1));
  for (const c of candidates) if (icons[c]) return c;
  return null;
}

const cache = new Map<string, string | null>();

function hue(s: string): number {
  let h = 0;
  for (const ch of s) h = (h * 31 + ch.charCodeAt(0)) % 360;
  return h;
}

function Monogram({ symbol, size }: { symbol: string; size: number }) {
  const s = (symbol.includes(":") ? symbol.split(":").pop()! : symbol).replace(/^k(?=[A-Z])/, "");
  const letters = s.slice(0, s.length > 4 ? 1 : 2).toUpperCase();
  const h = hue(s);
  return (
    <span
      aria-hidden
      className="inline-flex shrink-0 items-center justify-center rounded-full font-semibold leading-none"
      style={{
        width: size,
        height: size,
        fontSize: Math.max(7, Math.round(size * (letters.length > 1 ? 0.4 : 0.5))),
        background: `hsl(${h} 55% 22%)`,
        color: `hsl(${h} 90% 78%)`,
        boxShadow: `inset 0 0 0 1px hsl(${h} 50% 32%)`,
      }}
    >
      {letters}
    </span>
  );
}

export const CoinIcon = memo(function CoinIcon({ symbol, size = 16 }: { symbol: string; size?: number }) {
  const icons = useIcons((s) => s.icons);
  if (!icons) {
    ensureLoaded();
    return <Monogram symbol={symbol} size={size} />;
  }
  let uri = cache.get(symbol);
  if (uri === undefined) {
    const key = resolveKey(symbol, icons);
    uri = key ? `data:image/svg+xml;utf8,${encodeURIComponent(icons[key]!)}` : null;
    cache.set(symbol, uri);
  }
  if (!uri) return <Monogram symbol={symbol} size={size} />;
  return <img src={uri} width={size} height={size} alt="" draggable={false} className="shrink-0 rounded-full" />;
});
