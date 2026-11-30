import type { Fill } from "../bindings";

type Listener = (f: Fill[]) => void;
const listeners = new Set<Listener>();

export function onFills(f: Fill[]) {
  for (const l of listeners) l(f);
}

export function subscribeFills(l: Listener) {
  listeners.add(l);
  return () => listeners.delete(l);
}
