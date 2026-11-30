import { useEffect, useRef, useState } from "react";
import type { IChartApi, ISeriesApi, Time } from "lightweight-charts";
import { ipc } from "../../lib/ipc";
import { T, alpha } from "../../lib/theme";

export type Tool = "none" | "hline" | "trend" | "rect";

interface Pt {
  t: number;
  p: number;
}
interface Drawing {
  type: "hline" | "trend" | "rect";
  a: Pt;
  b?: Pt;
}

export function Drawings({
  chart,
  series,
  marketId,
  tool,
  onDone,
  clearSeq,
}: {
  chart: IChartApi | null;
  series: ISeriesApi<"Candlestick"> | null;
  marketId: string;
  tool: Tool;
  onDone: () => void;
  clearSeq: number;
}) {
  const [items, setItems] = useState<Drawing[]>([]);
  const [draft, setDraft] = useState<Pt | null>(null);
  const [hover, setHover] = useState<Pt | null>(null);
  const [, setFrame] = useState(0);
  const svg = useRef<SVGSVGElement>(null);
  const key = `drawings:${marketId}`;
  const keyRef = useRef(key);
  useEffect(() => {
    keyRef.current = key;
  }, [key]);

  useEffect(() => {
    let c = false;
    void ipc.getKv<Drawing[]>(key).then((d) => !c && setItems(d ?? []));
    return () => {
      c = true;
    };
  }, [key]);

  useEffect(() => {
    if (clearSeq === 0) return;
    setItems([]);
    void ipc.setKv(keyRef.current, []);
  }, [clearSeq]);

  useEffect(() => {
    if (!items.length && !draft) return;
    let id = 0;
    const loop = () => {
      setFrame((f) => (f + 1) % 1e6);
      id = requestAnimationFrame(loop);
    };
    id = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(id);
  }, [items.length, draft]);

  if (!chart || !series) return null;
  const ts = chart.timeScale();
  const xy = (pt: Pt) => ({ x: ts.timeToCoordinate((pt.t / 1000) as Time), y: series.priceToCoordinate(pt.p) });
  const toPt = (e: React.MouseEvent): Pt | null => {
    const r = svg.current!.getBoundingClientRect();
    const t = ts.coordinateToTime(e.clientX - r.left);
    const p = series.coordinateToPrice(e.clientY - r.top);
    return t == null || p == null ? null : { t: Number(t) * 1000, p };
  };
  const save = (next: Drawing[]) => {
    setItems(next);
    void ipc.setKv(key, next);
  };
  const onClick = (e: React.MouseEvent) => {
    const pt = toPt(e);
    if (!pt || tool === "none") return;
    if (tool === "hline") {
      save([...items, { type: "hline", a: pt }]);
      onDone();
    } else if (!draft) setDraft(pt);
    else {
      save([...items, { type: tool, a: draft, b: pt }]);
      setDraft(null);
      onDone();
    }
  };
  const width = svg.current?.clientWidth ?? 2000;
  const render = (d: Drawing, i: number | string) => {
    const a = xy(d.a);
    if (a.y == null) return null;
    if (d.type === "hline") return <line key={i} x1={0} x2={width} y1={a.y} y2={a.y} stroke={T.info} strokeWidth={1} />;
    const b = d.b ? xy(d.b) : null;
    if (!b || a.x == null || b.x == null || b.y == null) return null;
    if (d.type === "trend") return <line key={i} x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke={T.info} strokeWidth={1.5} />;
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
  return (
    <svg
      ref={svg}
      className="absolute inset-0 z-10 h-full w-full"
      style={{ pointerEvents: tool === "none" ? "none" : "auto", cursor: tool === "none" ? undefined : "crosshair" }}
      onClick={onClick}
      onMouseMove={(e) => draft && setHover(toPt(e))}
    >
      {items.map(render)}
      {draft && hover && render({ type: tool === "rect" ? "rect" : "trend", a: draft, b: hover }, "draft")}
    </svg>
  );
}
