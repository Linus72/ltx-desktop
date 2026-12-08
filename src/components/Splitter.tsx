import { useRef } from "react";

interface Props {
  axis: "x" | "y";
  onDrag: (delta: number) => void;
  onEnd?: () => void;
}

export function Splitter({ axis, onDrag, onEnd }: Props) {
  const last = useRef(0);
  const onPointerDown = (e: React.PointerEvent) => {
    e.preventDefault();
    (e.target as HTMLElement).setPointerCapture(e.pointerId);
    last.current = axis === "x" ? e.clientX : e.clientY;
  };
  const onPointerMove = (e: React.PointerEvent) => {
    if (!(e.target as HTMLElement).hasPointerCapture(e.pointerId)) return;
    const pos = axis === "x" ? e.clientX : e.clientY;
    const d = pos - last.current;
    if (d !== 0) {
      last.current = pos;
      onDrag(d);
    }
  };
  const onPointerUp = (e: React.PointerEvent) => {
    (e.target as HTMLElement).releasePointerCapture(e.pointerId);
    onEnd?.();
  };
  return (
    <div
      role="separator"
      aria-orientation={axis === "x" ? "vertical" : "horizontal"}
      className={`group relative shrink-0 ${axis === "x" ? "ltx-split-x w-1 cursor-col-resize" : "ltx-split-y h-1 cursor-row-resize"}`}
    >
      <div
        className={`pointer-events-none absolute rounded-full bg-accent opacity-0 transition-opacity group-hover:opacity-70 ${
          axis === "x" ? "inset-y-2 left-1/2 w-0.5 -translate-x-1/2" : "inset-x-2 top-1/2 h-0.5 -translate-y-1/2"
        }`}
      />
      <div
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        className={`absolute z-10 ${axis === "x" ? "-left-1 top-0 h-full w-3" : "-top-1 left-0 h-3 w-full"}`}
      />
    </div>
  );
}
