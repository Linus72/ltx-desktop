export function Slider({
  value,
  onChange,
  min = 0,
  max = 100,
  step = 1,
  marks = [0, 25, 50, 75, 100],
  format = (v: number) => `${v}%`,
  label,
}: {
  value: number;
  onChange: (v: number) => void;
  min?: number;
  max?: number;
  step?: number;
  marks?: number[];
  format?: (v: number) => string;
  label?: string;
}) {
  const pct = (v: number) => ((v - min) / (max - min || 1)) * 100;
  const fill = pct(value);
  return (
    <div className="flex flex-col gap-1">
      <div className="relative h-4">
        <div className="pointer-events-none absolute inset-x-[6px] top-1/2 h-0">
          {marks.map((m) => (
            <span
              key={m}
              className={`absolute top-0 size-[7px] -translate-x-1/2 -translate-y-1/2 rotate-45 rounded-[1px] border ${
                value >= m ? "border-accent bg-accent" : "border-strong bg-panel"
              }`}
              style={{ left: `${pct(m)}%` }}
            />
          ))}
        </div>
        <input
          type="range"
          min={min}
          max={max}
          step={step}
          value={value}
          aria-label={label}
          onChange={(e) => onChange(Number(e.target.value))}
          className="ltx-range relative"
          style={{ ["--fill" as string]: `${fill}%` }}
        />
      </div>
      <div className="relative h-3.5 text-[10px] tnum">
        {marks.map((m, i) => (
          <button
            key={m}
            type="button"
            onClick={() => onChange(m)}
            className={`absolute -translate-x-1/2 ${value === m ? "text-primary" : "text-muted hover:text-secondary"}`}
            style={{
              left: `calc(6px + (100% - 12px) * ${pct(m) / 100})`,
              transform: i === 0 ? "none" : i === marks.length - 1 ? "translateX(-100%)" : undefined,
            }}
          >
            {format(m)}
          </button>
        ))}
      </div>
    </div>
  );
}
