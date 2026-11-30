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
      className={`group relative shrink-0 bg-hairline ${axis === "x" ? "w-px cursor-col-resize" : "h-px cursor-row-resize"}`}
    >
      <div
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        className={`absolute z-10 group-hover:bg-strong ${
          axis === "x" ? "-left-1 top-0 h-full w-[9px]" : "-top-1 left-0 h-[9px] w-full"
        } bg-clip-content`}
      />
    </div>
  );
}
