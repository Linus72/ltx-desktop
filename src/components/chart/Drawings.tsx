import { useEffect, useRef, useState } from "react";
import type { IChartApi, ISeriesApi, Logical, Time } from "lightweight-charts";
import { ipc } from "../../lib/ipc";
import { T, alpha } from "../../lib/theme";
import { t } from "../../lib/i18n";
import { fmtNum } from "../../lib/format";

export type Tool = "none" | "hline" | "vline" | "trend" | "rect" | "fib" | "measure";
type Kind = Exclude<Tool, "none" | "measure">;

interface Pt {
  t: number;
  p: number;
}
interface Drawing {
  type: Kind;
  a: Pt;
  b?: Pt;
}
interface LPt {
  l: number;
  p: number;
}
interface Measure {
  a: LPt;
  b: LPt;
  fixed: boolean;
}

const FIB = [0, 0.236, 0.382, 0.5, 0.618, 0.786, 1];
const MONO = "JetBrains Mono Variable, ui-monospace, monospace";

function span(ms: number) {
  const m = Math.round(Math.abs(ms) / 60000);
  const d = Math.floor(m / 1440);
  const h = Math.floor((m % 1440) / 60);
  const mm = m % 60;
  const parts = [d ? t("{n} T", { n: d }) : "", h ? `${h} h` : "", mm && !d ? `${mm} min` : ""].filter(Boolean);
  return parts.join(" ") || "0 min";
}

export function Drawings({
  chart,
  series,
  marketId,
  tool,
  onDone,
  clearSeq,
  undoSeq,
  hidden,
  barMs,
  dp,
  seed,
}: {
  chart: IChartApi | null;
  series: ISeriesApi<"Candlestick"> | null;
  marketId: string;
  tool: Tool;
  onDone: () => void;
  clearSeq: number;
  undoSeq: number;
  hidden: boolean;
  barMs: number;
  dp: number;
  seed: { x: number; y: number; n: number } | null;
}) {
  const [items, setItems] = useState<Drawing[]>([]);
  const [draft, setDraft] = useState<Pt | null>(null);
  const [hover, setHover] = useState<Pt | null>(null);
  const [measure, setMeasure] = useState<Measure | null>(null);
  const [, setFrame] = useState(0);
  const svg = useRef<SVGSVGElement>(null);
  const key = `drawings:${marketId}`;
  const keyRef = useRef(key);
  const doneRef = useRef(onDone);
  useEffect(() => {
    keyRef.current = key;
    doneRef.current = onDone;
  });

  useEffect(() => {
    let c = false;
    void ipc.getKv<Drawing[]>(key).then((d) => !c && setItems(d ?? []));
    return () => {
      c = true;
    };
  }, [key]);

  useEffect(() => {
    setMeasure(null);
    setDraft(null);
  }, [marketId, barMs]);

  useEffect(() => {
    if (tool !== "none") return;
    setDraft(null);
    setHover(null);
    setMeasure(null);
  }, [tool]);

  useEffect(() => {
    if (clearSeq === 0) return;
    setItems([]);
    void ipc.setKv(keyRef.current, []);
  }, [clearSeq]);

  useEffect(() => {
    if (undoSeq === 0) return;
    setItems((cur) => {
      const next = cur.slice(0, -1);
      void ipc.setKv(keyRef.current, next);
      return next;
    });
  }, [undoSeq]);

  useEffect(() => {
    if (!seed || !chart || !series) return;
    const l = chart.timeScale().coordinateToLogical(seed.x);
    const p = series.coordinateToPrice(seed.y);
    if (l == null || p == null) return;
    setMeasure({ a: { l: Number(l), p }, b: { l: Number(l), p }, fixed: false });
  }, [seed, chart, series]);

  useEffect(() => {
    if (tool === "none") return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      setDraft(null);
      setMeasure(null);
      doneRef.current();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [tool]);

  const live = (items.length > 0 && !hidden) || Boolean(draft) || Boolean(measure);
  useEffect(() => {
    if (!live) return;
    let id = 0;
    const loop = () => {
      setFrame((f) => (f + 1) % 1e6);
      id = requestAnimationFrame(loop);
    };
    id = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(id);
  }, [live]);

  if (!chart || !series) return null;
  const ts = chart.timeScale();
  const xy = (pt: Pt) => ({ x: ts.timeToCoordinate((pt.t / 1000) as Time), y: series.priceToCoordinate(pt.p) });
  const local = (e: React.MouseEvent) => {
    const r = svg.current!.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  const toPt = (e: React.MouseEvent): Pt | null => {
    const { x, y } = local(e);
    const tm = ts.coordinateToTime(x);
    const p = series.coordinateToPrice(y);
    return tm == null || p == null ? null : { t: Number(tm) * 1000, p };
  };
  const toLPt = (e: React.MouseEvent): LPt | null => {
    const { x, y } = local(e);
    const l = ts.coordinateToLogical(x);
    const p = series.coordinateToPrice(y);
    return l == null || p == null ? null : { l: Number(l), p };
  };
  const save = (next: Drawing[]) => {
    setItems(next);
    void ipc.setKv(key, next);
  };
  const onClick = (e: React.MouseEvent) => {
    if (tool === "none") return;
    e.stopPropagation();
    if (tool === "measure") {
      const lp = toLPt(e);
      if (!lp) return;
      if (!measure) setMeasure({ a: lp, b: lp, fixed: false });
      else if (!measure.fixed) setMeasure({ ...measure, b: lp, fixed: true });
      else {
        setMeasure(null);
        onDone();
      }
      return;
    }
    const pt = toPt(e);
    if (!pt) return;
    if (tool === "hline" || tool === "vline") {
      save([...items, { type: tool, a: pt }]);
      onDone();
    } else if (!draft) setDraft(pt);
    else {
      save([...items, { type: tool, a: draft, b: pt }]);
      setDraft(null);
      setHover(null);
      onDone();
    }
  };
  const onMove = (e: React.MouseEvent) => {
    if (draft) setHover(toPt(e));
    if (measure && !measure.fixed) {
      const lp = toLPt(e);
      if (lp) setMeasure({ ...measure, b: lp });
    }
  };

  const width = svg.current?.clientWidth ?? 2000;
  const height = svg.current?.clientHeight ?? 2000;
  const price = (p: number) => fmtNum(p.toFixed(dp));

  const render = (d: Drawing, i: number | string) => {
    const a = xy(d.a);
    if (d.type === "hline") return a.y == null ? null : <line key={i} x1={0} x2={width} y1={a.y} y2={a.y} stroke={T.info} strokeWidth={1} />;
    if (d.type === "vline") return a.x == null ? null : <line key={i} x1={a.x} x2={a.x} y1={0} y2={height} stroke={T.info} strokeWidth={1} />;
    const b = d.b ? xy(d.b) : null;
    if (!b || a.x == null || a.y == null || b.x == null || b.y == null) return null;
    if (d.type === "trend") return <line key={i} x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke={T.info} strokeWidth={1.5} />;
    if (d.type === "fib") {
      const x1 = Math.min(a.x, b.x);
      const x2 = Math.max(a.x, b.x);
      const lv = FIB.map((f) => {
        const p = d.b!.p - (d.b!.p - d.a.p) * f;
        return { f, p, y: series.priceToCoordinate(p) };
      });
      return (
        <g key={i}>
          {lv.slice(1).map((l, j) => {
            const prev = lv[j]!;
            if (l.y == null || prev.y == null) return null;
            return (
              <rect
                key={`z${l.f}`}
                x={x1}
                y={Math.min(l.y, prev.y)}
                width={x2 - x1}
                height={Math.abs(l.y - prev.y)}
                fill={alpha(T.info, j % 2 ? 0.05 : 0.1)}
              />
            );
          })}
          {lv.map((l) =>
            l.y == null ? null : (
              <g key={l.f}>
                <line x1={x1} x2={x2} y1={l.y} y2={l.y} stroke={T.info} strokeOpacity={l.f === 0 || l.f === 1 ? 0.9 : 0.55} strokeWidth={1} />
                <text x={x1 + 4} y={l.y - 3} fill={T.secondary} fontSize={10} fontFamily={MONO}>
                  {l.f} ({price(l.p)})
                </text>
              </g>
            ),
          )}
          <line x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke={T.info} strokeOpacity={0.5} strokeDasharray="3 3" strokeWidth={1} />
        </g>
      );
    }
    return (
      <rect
        key={i}
        x={Math.min(a.x, b.x)}
        y={Math.min(a.y, b.y)}
        width={Math.abs(b.x - a.x)}
        height={Math.abs(b.y - a.y)}
        fill={alpha(T.info, 0.12)}
        stroke={T.info}
        strokeWidth={1}
      />
    );
  };

  let ruler: React.ReactNode = null;
  let label: React.ReactNode = null;
  if (measure) {
    const ax = ts.logicalToCoordinate(measure.a.l as Logical);
    const bx = ts.logicalToCoordinate(measure.b.l as Logical);
    const ay = series.priceToCoordinate(measure.a.p);
    const by = series.priceToCoordinate(measure.b.p);
    if (ax != null && bx != null && ay != null && by != null) {
      const up = measure.b.p >= measure.a.p;
      const c = up ? T.long : T.short;
      const m = up ? "url(#ltx-arrow-long)" : "url(#ltx-arrow-short)";
      const top = Math.min(ay, by);
      const bottom = Math.max(ay, by);
      const mx = (ax + bx) / 2;
      const my = (ay + by) / 2;
      const diff = measure.b.p - measure.a.p;
      const pct = measure.a.p ? (diff / measure.a.p) * 100 : 0;
      const bars = Math.round(measure.b.l - measure.a.l);
      const sign = diff >= 0 ? "+" : "−";
      ruler = (
        <g>
          <rect x={Math.min(ax, bx)} y={top} width={Math.abs(bx - ax)} height={bottom - top} fill={alpha(c, 0.14)} />
          {Math.abs(by - ay) > 4 && <line x1={mx} x2={mx} y1={ay} y2={by} stroke={c} strokeWidth={1.25} markerEnd={m} />}
          {Math.abs(bx - ax) > 4 && <line x1={ax} x2={bx} y1={my} y2={my} stroke={c} strokeWidth={1.25} markerEnd={m} />}
        </g>
      );
      const above = up ? top > 56 : bottom > height - 56;
      label = (
        <div
          className="pointer-events-none absolute z-20 flex flex-col items-center gap-0.5 whitespace-nowrap rounded-control border bg-elevated px-2 py-1 text-label tnum shadow-lg"
          style={{
            left: Math.min(Math.max(mx, 80), width - 80),
            top: above ? top - 6 : bottom + 6,
            transform: `translate(-50%, ${above ? "-100%" : "0"})`,
            borderColor: c,
          }}
        >
          <span style={{ color: c }}>
            {sign}
            {price(Math.abs(diff))} ({sign}
            {Math.abs(pct).toFixed(2)}%)
          </span>
          <span className="text-secondary">
            {t("{n} Kerzen", { n: Math.abs(bars) })}, {span(bars * barMs)}
          </span>
        </div>
      );
    }
  }

  return (
    <>
      <svg
        ref={svg}
        className="absolute inset-0 z-10 h-full w-full"
        style={{ pointerEvents: tool === "none" ? "none" : "auto", cursor: tool === "none" ? undefined : "crosshair" }}
        onClick={onClick}
        onMouseMove={onMove}
      >
        <defs>
          {(
            [
              ["ltx-arrow-long", T.long],
              ["ltx-arrow-short", T.short],
            ] as const
          ).map(([id, c]) => (
            <marker key={id} id={id} viewBox="0 0 10 10" refX="8" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
              <path d="M0,0 L10,5 L0,10 z" fill={c} />
            </marker>
          ))}
        </defs>
        {!hidden && items.map(render)}
        {draft && hover && tool !== "none" && tool !== "measure" && tool !== "hline" && tool !== "vline" && render({ type: tool, a: draft, b: hover }, "draft")}
        {ruler}
      </svg>
      {label}
    </>
  );
}
