import type { ReactNode } from "react";

export function Panel({
  children,
  className = "",
  style,
  ...rest
}: {
  children: ReactNode;
  className?: string;
  style?: React.CSSProperties;
  "data-tour"?: string;
}) {
  return (
    <section {...rest} style={style} className={`ltx-panel flex min-h-0 min-w-0 flex-col overflow-hidden rounded-panel border border-hairline bg-panel ${className}`}>
      {children}
    </section>
  );
}

export function PanelHeader({ children, className = "" }: { children: ReactNode; className?: string }) {
  return (
    <div className={`flex h-8 shrink-0 items-center gap-2 px-3 text-label text-secondary hairline-b ${className}`}>
      {children}
    </div>
  );
}

export function Tabs<T extends string>({
  tabs,
  value,
  onChange,
  className = "",
}: {
  tabs: { id: T; label: string; badge?: number; icon?: React.ComponentType<{ size?: number; strokeWidth?: number }> }[];
  value: T;
  onChange: (v: T) => void;
  className?: string;
}) {
  return (
    <div className={`flex h-8 shrink-0 items-stretch gap-4 px-3 hairline-b ${className}`} role="tablist">
      {tabs.map((t) => (
        <button
          key={t.id}
          role="tab"
          aria-selected={value === t.id}
          onClick={() => onChange(t.id)}
          className={`relative flex items-center gap-1 text-data ${
            value === t.id ? "text-primary" : "text-secondary hover:text-primary"
          }`}
        >
          {t.icon && <t.icon size={13} strokeWidth={1.75} />}
          {t.label}
          {t.badge != null && t.badge > 0 && (
            <span className="rounded-full bg-hover px-1.5 text-[10px] leading-4 tnum text-secondary">{t.badge}</span>
          )}
          {value === t.id && <span className="absolute inset-x-0 bottom-0 h-px bg-accent" />}
        </button>
      ))}
    </div>
  );
}
