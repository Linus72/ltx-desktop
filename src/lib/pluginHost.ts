import type { PluginInfo, PluginPermission } from "../bindings";

export const PLUGIN_API = 1;

export type HostType = "init" | "candles" | "ticker" | "markets" | "book";
type DataType = Exclude<HostType, "init">;

export interface PluginPoint {
  t: number;
  v: number;
}

export interface PluginLine {
  id: string;
  name: string;
  color: string | null;
  width: number;
  points: PluginPoint[];
}

export type MarkerPosition = "above" | "below";
export type MarkerShape = "arrowUp" | "arrowDown" | "circle" | "square";

export interface PluginMarker {
  t: number;
  position: MarkerPosition;
  shape: MarkerShape;
  color: string | null;
  text: string;
}

export interface BridgeHandlers {
  lines?: (lines: PluginLine[]) => void;
  markers?: (markers: PluginMarker[]) => void;
  ready?: () => void;
}

const COLOR = /^(#[0-9a-fA-F]{3,8}|rgba?\(\s*[\d.]+%?\s*,\s*[\d.]+%?\s*,\s*[\d.]+%?\s*(,\s*[\d.]+\s*)?\))$/;
const ID = /^[A-Za-z0-9_-]{1,32}$/;
const MAX_LINES = 8;
const MAX_POINTS = 5000;
const MAX_MARKERS = 500;
const MAX_PER_SEC = 20;
const SHAPES: MarkerShape[] = ["arrowUp", "arrowDown", "circle", "square"];

const num = (x: unknown): x is number => typeof x === "number" && Number.isFinite(x);
const str = (x: unknown, max: number) => (typeof x === "string" ? x.slice(0, max) : "");
const color = (x: unknown) => (typeof x === "string" && COLOR.test(x) ? x : null);

function parseLines(data: unknown): PluginLine[] | null {
  const raw = (data as { lines?: unknown } | null)?.lines;
  if (!Array.isArray(raw)) return null;
  const out: PluginLine[] = [];
  for (const l of raw.slice(0, MAX_LINES)) {
    if (!l || typeof l !== "object") continue;
    const o = l as Record<string, unknown>;
    if (typeof o.id !== "string" || !ID.test(o.id) || !Array.isArray(o.points)) continue;
    const points: PluginPoint[] = [];
    let last = -Infinity;
    for (const p of o.points.slice(-MAX_POINTS)) {
      const q = p as Record<string, unknown> | null;
      if (!q || !num(q.t) || !num(q.v) || q.t <= last) continue;
      last = q.t;
      points.push({ t: q.t, v: q.v });
    }
    const width = num(o.width) ? Math.min(4, Math.max(1, Math.round(o.width))) : 2;
    out.push({ id: o.id, name: str(o.name, 40) || o.id, color: color(o.color), width, points });
  }
  return out;
}

function parseMarkers(data: unknown): PluginMarker[] | null {
  const raw = (data as { markers?: unknown } | null)?.markers;
  if (!Array.isArray(raw)) return null;
  const out: PluginMarker[] = [];
  for (const m of raw.slice(-MAX_MARKERS)) {
    const o = m as Record<string, unknown> | null;
    if (!o || !num(o.t)) continue;
    const position: MarkerPosition = o.position === "below" ? "below" : "above";
    const shape = SHAPES.includes(o.shape as MarkerShape) ? (o.shape as MarkerShape) : position === "below" ? "arrowUp" : "arrowDown";
    out.push({ t: o.t, position, shape, color: color(o.color), text: str(o.text, 24) });
  }
  return out.sort((a, b) => a.t - b.t);
}

export class PluginBridge {
  private ready = false;
  private latest = new Map<DataType, unknown>();
  private stamps: number[] = [];
  private readonly listener = (e: MessageEvent) => this.receive(e);

  constructor(
    private readonly frame: HTMLIFrameElement,
    readonly info: PluginInfo,
    private readonly initData: () => Record<string, unknown>,
    private readonly handlers: BridgeHandlers = {},
  ) {
    window.addEventListener("message", this.listener);
  }

  dispose() {
    window.removeEventListener("message", this.listener);
    this.latest.clear();
  }

  has(p: PluginPermission) {
    return Boolean(this.info.manifest?.permissions.includes(p) && this.info.approved.includes(p));
  }

  send(type: DataType, data: unknown) {
    if (!this.has(type)) return;
    this.latest.set(type, data);
    if (this.ready) this.post(type, data);
  }

  private post(type: HostType, data: unknown) {
    this.frame.contentWindow?.postMessage({ ltx: PLUGIN_API, type, data }, "*");
  }

  private limited() {
    const now = Date.now();
    this.stamps = this.stamps.filter((t) => now - t < 1000);
    this.stamps.push(now);
    return this.stamps.length > MAX_PER_SEC;
  }

  private receive(e: MessageEvent) {
    if (e.source !== this.frame.contentWindow || e.origin !== "null") return;
    const m = e.data as { ltx?: unknown; type?: unknown; data?: unknown } | null;
    if (!m || typeof m !== "object" || m.ltx !== PLUGIN_API || typeof m.type !== "string") return;
    if (this.limited()) return;
    const indicator = this.info.manifest?.type === "indicator";
    switch (m.type) {
      case "ready": {
        this.ready = true;
        const permissions = this.info.manifest?.permissions.filter((p) => this.has(p)) ?? [];
        this.post("init", { api: PLUGIN_API, id: this.info.manifest?.id, permissions, ...this.initData() });
        for (const [t, d] of this.latest) this.post(t, d);
        this.handlers.ready?.();
        break;
      }
      case "lines": {
        const lines = indicator ? parseLines(m.data) : null;
        if (lines) this.handlers.lines?.(lines);
        break;
      }
      case "markers": {
        const markers = indicator ? parseMarkers(m.data) : null;
        if (markers) this.handlers.markers?.(markers);
        break;
      }
    }
  }
}
