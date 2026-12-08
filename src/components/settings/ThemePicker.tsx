import { useState, type CSSProperties } from "react";
import { Check } from "lucide-react";
import { ACCENTS, THEMES, applyAppearance, styleOf, themeById, type ThemeDef } from "../../lib/themes";
import { t } from "../../lib/i18n";
import { ColorRing } from "../ColorRing";
import { LogoMark } from "../Logo";
import { useSettings } from "../../stores/settings";
import { Checkbox, Segmented } from "../ui";

const CANDLES = [
  [30, 18, 34, 14, 1], [28, 20, 31, 16, 0], [24, 16, 27, 12, 1], [20, 10, 22, 8, 1], [14, 12, 18, 9, 0],
  [16, 8, 18, 5, 1], [10, 9, 13, 6, 0], [12, 6, 14, 4, 1], [8, 4, 10, 2, 1], [6, 7, 9, 4, 0],
];

export function ThemePreview({ t, upRed }: { t: ThemeDef; upRed?: boolean }) {
  const p = t.p;
  const st = styleOf(t);
  const surface = { ...p, ...st.translucent };
  const spaced = st.surface !== "flat";
  const glass = st.surface === "glass";
  const up = upRed ? p.short : p.long;
  const down = upRed ? p.long : p.short;
  const sheen = t.light
    ? "linear-gradient(180deg, rgb(255 255 255 / 0.8), rgb(255 255 255 / 0.35))"
    : "linear-gradient(180deg, rgb(255 255 255 / 0.09), rgb(255 255 255 / 0.02))";
  const tile: CSSProperties = {
    background: surface.panel,
    borderRadius: spaced ? Math.max(3, st.radius[1] / 4) : 0,
    ...(glass && { backgroundImage: sheen, boxShadow: `inset 0 0 0 0.5px ${t.light ? "rgb(255 255 255 / 0.9)" : "rgb(255 255 255 / 0.14)"}` }),
  };
  const trade = st.pill ? "rounded-full" : "rounded-sm";
  return (
    <div
      className="flex h-24 w-full flex-col overflow-hidden rounded-control border"
      style={{
        background: st.ambient ?? (spaced ? p.base : p.hairline),
        borderColor: p.strong,
        gap: spaced ? 3 : 1,
        padding: spaced ? 3 : 0,
        borderRadius: spaced ? 8 : undefined,
      }}
    >
      <div className="flex h-3 shrink-0 items-center gap-1 px-1.5" style={spaced ? { ...tile, background: glass ? surface.panel : "transparent" } : tile}>
        <span className="size-1.5 rounded-[2px]" style={{ background: p.accent }} />
        <span className="h-1 w-6 rounded" style={{ background: p.secondary, opacity: 0.6 }} />
        <span className="h-1 w-4 rounded" style={{ background: p.muted, opacity: 0.6 }} />
      </div>
      <div className="flex min-h-0 flex-1" style={{ gap: spaced ? 3 : 1 }}>
        <svg viewBox="0 0 60 40" preserveAspectRatio="none" className="flex-[3]" style={tile}>
          {CANDLES.map(([o, c, h, l, g], i) => (
            <g key={i}>
              <line x1={4 + i * 5.6} x2={4 + i * 5.6} y1={l} y2={h} stroke={g ? up : down} strokeWidth={0.6} />
              <rect x={2.4 + i * 5.6} y={Math.min(o!, c!)} width={3.2} height={Math.max(1, Math.abs(o! - c!))} fill={g ? up : down} />
            </g>
          ))}
        </svg>
        <div className="flex flex-1 flex-col justify-center gap-[2px] px-1" style={tile}>
          {[70, 50, 35].map((w) => (
            <span key={`a${w}`} className="h-[3px] self-end rounded-sm" style={{ width: `${w}%`, background: down, opacity: 0.5 }} />
          ))}
          <span className="h-[3px] w-full rounded-sm" style={{ background: surface.elevated }} />
          {[40, 60, 80].map((w) => (
            <span key={`b${w}`} className="h-[3px] self-end rounded-sm" style={{ width: `${w}%`, background: up, opacity: 0.5 }} />
          ))}
        </div>
        <div className="flex flex-1 flex-col justify-end gap-[3px] p-1" style={tile}>
          <span className={`h-1.5 ${trade}`} style={{ background: up }} />
          <span className={`h-1.5 ${trade}`} style={{ background: down }} />
        </div>
      </div>
    </div>
  );
}

export function AccentPicker({ compact = false }: { compact?: boolean }) {
  const s = useSettings((x) => x.s);
  const save = useSettings((x) => x.save);
  const [custom, setCustom] = useState(false);
  if (!s) return null;
  const current = (s.accent ?? themeById(s.theme).p.accent).toUpperCase();
  return (
    <div className="flex flex-col gap-2">
      {!compact && (
        <div className="flex items-center gap-3">
          <LogoMark size={28} />
          <div className="flex flex-col">
            <span className="text-data font-semibold text-primary">{t("Akzentfarbe")}</span>
            <span className="text-label text-muted">{t("Gilt für Logo, Buttons, Hervorhebungen und das App-Icon im Dock.")}</span>
          </div>
        </div>
      )}
      <div className="flex flex-wrap items-center gap-2">
        {ACCENTS.map((a) => (
          <button
            key={a.hex}
            title={t(a.name)}
            aria-label={t("Akzent {name}", { name: t(a.name) })}
            onClick={() => void save({ accent: a.hex })}
            className="relative size-7 rounded-full border border-strong transition-transform hover:scale-110"
            style={{ background: a.hex, boxShadow: current === a.hex ? `0 0 0 2px var(--color-panel), 0 0 0 4px ${a.hex}` : undefined }}
          />
        ))}
        <button
          title={t("Eigene Farbe")}
          aria-label={t("Eigene Akzentfarbe wählen")}
          aria-expanded={custom}
          onClick={() => setCustom((v) => !v)}
          className="relative size-7 rounded-full border border-strong transition-transform hover:scale-110"
          style={{
            background: "conic-gradient(#f87171, #facc15, #34d399, #38bdf8, #a78bfa, #f472b6, #f87171)",
            boxShadow: custom || (s.accent && !ACCENTS.some((a) => a.hex === current)) ? `0 0 0 2px var(--color-panel), 0 0 0 4px ${current}` : undefined,
          }}
        />
        {s.accent && (
          <button onClick={() => void save({ accent: null })} className="ml-1 text-label text-muted hover:text-primary">
            {t("Farbe vom Design")}
          </button>
        )}
      </div>
      {custom && (
        <div className="mt-1 fade-in">
          <ColorRing
            size={compact ? 150 : 168}
            value={current}
            onPreview={(hex) => applyAppearance({ theme: s.theme, density: s.density, upRed: s.upRed, accent: hex })}
            onCommit={(hex) => void save({ accent: hex })}
          />
        </div>
      )}
    </div>
  );
}

export function ThemeCard({ th, on, upRed, tag, onPick }: { th: ThemeDef; on: boolean; upRed: boolean; tag?: string | null; onPick: () => void }) {
  const st = styleOf(th);
  const badge = tag === undefined ? (th.isNew ? t("Neu") : null) : tag;
  return (
    <button
      onClick={onPick}
      aria-pressed={on}
      className={`group flex flex-col gap-2 rounded-panel border p-2 text-left transition-all ${on ? "border-accent" : "border-hairline hover:border-strong"}`}
      style={on ? { boxShadow: "0 0 0 1px var(--color-accent), 0 0 24px color-mix(in srgb, var(--color-accent) 25%, transparent)" } : undefined}
    >
      <ThemePreview t={th} upRed={upRed} />
      <div className="flex items-center gap-1.5">
        <span className="text-data font-semibold text-primary" style={{ fontFamily: st.font, fontFeatureSettings: st.features }}>
          {t(th.name)}
        </span>
        {badge && (
          <span className="rounded-full border border-accent/50 px-1.5 text-[9px] font-semibold uppercase leading-[14px] tracking-wider text-accent">{badge}</span>
        )}
        <span className="flex-1" />
        {on && <Check size={14} className="text-accent" />}
      </div>
      <span className="text-label text-muted">{t(th.hint)}</span>
    </button>
  );
}

export function ThemePicker({ columns = 3 }: { columns?: number }) {
  const s = useSettings((x) => x.s);
  const save = useSettings((x) => x.save);
  if (!s) return null;
  return (
    <div className="flex flex-col gap-4">
      <div className="grid gap-3" style={{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` }}>
        {THEMES.map((th) => (
          <ThemeCard key={th.id} th={th} on={s.theme === th.id} upRed={s.upRed} onPick={() => void save({ theme: th.id })} />
        ))}
      </div>
      <AccentPicker />
      <div className="flex flex-wrap items-center gap-6">
        <div className="flex items-center gap-2">
          <span className="text-label text-muted">{t("Dichte")}</span>
          <Segmented
            className="w-60"
            value={s.density}
            onChange={(v) => void save({ density: v })}
            options={[
              { id: "kompakt", label: t("Kompakt") },
              { id: "komfort", label: t("Komfortabel") },
            ]}
          />
        </div>
        <Checkbox checked={s.upRed} onChange={(v) => void save({ upRed: v })} label={t("Rot für steigende Kurse")} />
        <Checkbox checked={s.showTicker} onChange={(v) => void save({ showTicker: v })} label={t("Favoriten-Leiste")} />
      </div>
    </div>
  );
}
