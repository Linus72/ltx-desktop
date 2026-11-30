import { useEffect, useRef, useState } from "react";
import { isHex } from "../lib/themes";
import { t } from "../lib/i18n";

type Hsv = [number, number, number];

function hexToHsv(hex: string): Hsv {
  const n = parseInt(hex.slice(1), 16);
  const r = ((n >> 16) & 255) / 255;
  const g = ((n >> 8) & 255) / 255;
  const b = (n & 255) / 255;
  const max = Math.max(r, g, b);
  const d = max - Math.min(r, g, b);
  let h = 0;
  if (d) {
    if (max === r) h = ((g - b) / d) % 6;
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
    h *= 60;
    if (h < 0) h += 360;
  }
  return [h, max ? d / max : 0, max];
}

function hsvToHex([h, s, v]: Hsv): string {
  const f = (n: number) => {
    const k = (n + h / 60) % 6;
    return v - v * s * Math.max(0, Math.min(k, 4 - k, 1));
  };
  const to = (x: number) =>
    Math.round(x * 255)
      .toString(16)
      .padStart(2, "0");
  return `#${to(f(5))}${to(f(3))}${to(f(1))}`.toUpperCase();
}

const clamp = (x: number) => Math.min(1, Math.max(0, x));

export function ColorRing({
  value,
  onPreview,
  onCommit,
  size = 168,
}: {
  value: string;
  onPreview: (hex: string) => void;
  onCommit: (hex: string) => void;
  size?: number;
}) {
  const [hsv, setHsv] = useState<Hsv>(() => hexToHsv(isHex(value) ? value : "#C8FF2E"));
  const [text, setText] = useState(value);
  const ref = useRef<HTMLDivElement>(null);
  const mode = useRef<"hue" | "sv" | null>(null);
  const frame = useRef(0);

  useEffect(() => {
    if (mode.current || !isHex(value)) return;
    setHsv((p) => {
      if (value.toUpperCase() === hsvToHex(p)) return p;
      const n = hexToHsv(value);
      return n[1] === 0 ? [p[0], n[1], n[2]] : n;
    });
    setText(value.toUpperCase());
  }, [value]);

  const T = 18;
  const c = size / 2;
  const side = Math.floor((c - T - 8) * Math.SQRT2);
  const rMid = c - T / 2;
  const hex = hsvToHex(hsv);

  const update = (next: Hsv) => {
    setHsv(next);
    const h = hsvToHex(next);
    setText(h);
    cancelAnimationFrame(frame.current);
    frame.current = requestAnimationFrame(() => onPreview(h));
  };

  const at = (e: React.PointerEvent) => {
    const r = ref.current!.getBoundingClientRect();
    return { x: e.clientX - r.left - c, y: e.clientY - r.top - c };
  };

  const apply = (x: number, y: number) => {
    if (mode.current === "hue") {
      let deg = (Math.atan2(x, -y) * 180) / Math.PI;
      if (deg < 0) deg += 360;
      update([deg, hsv[1], hsv[2]]);
    } else if (mode.current === "sv") {
      update([hsv[0], clamp((x + side / 2) / side), clamp(1 - (y + side / 2) / side)]);
    }
  };

  const onDown = (e: React.PointerEvent) => {
    const { x, y } = at(e);
    const dist = Math.hypot(x, y);
    if (dist >= c - T - 4 && dist <= c + 2) mode.current = "hue";
    else if (Math.abs(x) <= side / 2 + 4 && Math.abs(y) <= side / 2 + 4) mode.current = "sv";
    else return;
    e.preventDefault();
    ref.current!.setPointerCapture(e.pointerId);
    apply(x, y);
  };
  const onMove = (e: React.PointerEvent) => {
    if (!mode.current) return;
    const { x, y } = at(e);
    apply(x, y);
  };
  const onUp = (e: React.PointerEvent) => {
    if (!mode.current) return;
    mode.current = null;
    ref.current!.releasePointerCapture(e.pointerId);
    onCommit(hex);
  };

  const hueRad = (hsv[0] * Math.PI) / 180;
  const mask = `radial-gradient(farthest-side, transparent calc(100% - ${T}px), #000 calc(100% - ${T - 1}px))`;

  return (
    <div className="flex items-center gap-4">
      <div
        ref={ref}
        className="relative shrink-0 touch-none select-none"
        style={{ width: size, height: size }}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={onUp}
        onPointerCancel={onUp}
        role="application"
        aria-label={t("Farbring: außen Farbton, innen Sättigung und Helligkeit")}
      >
        <div
          className="absolute inset-0 cursor-pointer rounded-full"
          style={{
            background: "conic-gradient(#f00, #ff0, #0f0, #0ff, #00f, #f0f, #f00)",
            WebkitMaskImage: mask,
            maskImage: mask,
          }}
        />
        <span
          className="pointer-events-none absolute size-4 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white shadow-[0_0_0_1px_rgba(0,0,0,.5)]"
          style={{ left: c + rMid * Math.sin(hueRad), top: c - rMid * Math.cos(hueRad), background: hsvToHex([hsv[0], 1, 1]) }}
        />
        <div
          className="absolute cursor-crosshair rounded-[4px]"
          style={{
            left: c - side / 2,
            top: c - side / 2,
            width: side,
            height: side,
            background: `linear-gradient(to top, #000, transparent), linear-gradient(to right, #fff, ${hsvToHex([hsv[0], 1, 1])})`,
          }}
        >
          <span
            className="pointer-events-none absolute size-3.5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white shadow-[0_0_0_1px_rgba(0,0,0,.5)]"
            style={{ left: hsv[1] * side, top: (1 - hsv[2]) * side, background: hex }}
          />
        </div>
      </div>
      <div className="flex min-w-0 flex-col gap-2">
        <span className="size-10 rounded-panel border border-strong" style={{ background: hex }} />
        <input
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && (e.currentTarget as HTMLInputElement).blur()}
          onBlur={() => {
            const v = text.startsWith("#") ? text : `#${text}`;
            if (isHex(v)) {
              const n = hexToHsv(v);
              setHsv(n);
              setText(v.toUpperCase());
              onCommit(v.toUpperCase());
            } else setText(hex);
          }}
          spellCheck={false}
          aria-label={t("Hex-Farbwert")}
          className="h-input w-24 rounded-control border border-hairline bg-base px-2 text-data uppercase tnum text-primary outline-none focus:border-accent"
        />
      </div>
    </div>
  );
}
