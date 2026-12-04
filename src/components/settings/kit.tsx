import type { ReactNode } from "react";
import type { LucideIcon } from "lucide-react";

export function Toggle({ checked, onChange, label, disabled }: { checked: boolean; onChange: (v: boolean) => void; label: string; disabled?: boolean }) {
  return (
    <button
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={`relative h-5 w-9 shrink-0 rounded-full transition-colors disabled:opacity-40 ${checked ? "bg-accent" : "bg-strong"}`}
    >
      <span
        className={`absolute left-0 top-0.5 size-4 rounded-full shadow-sm transition-transform ${checked ? "translate-x-[18px] bg-accent-on" : "translate-x-0.5 bg-secondary"}`}
      />
    </button>
  );
}

export function SectionHeader({ icon: Icon, title, description }: { icon: LucideIcon; title: string; description: string }) {
  return (
    <div className="mb-5 flex items-start gap-3 fade-in">
      <span className="flex size-10 shrink-0 items-center justify-center rounded-panel bg-elevated text-accent">
        <Icon size={20} strokeWidth={1.75} />
      </span>
      <div className="flex flex-col gap-0.5">
        <h2 className="text-[18px] font-semibold leading-6 text-primary">{title}</h2>
        <p className="text-data leading-5 text-secondary">{description}</p>
      </div>
    </div>
  );
}

export function SettingCard({ title, children, footer }: { title?: string; children: ReactNode; footer?: ReactNode }) {
  return (
    <section className="mb-4 overflow-hidden rounded-panel border border-hairline bg-panel">
      {title && <div className="px-4 pb-1 pt-3 text-label font-semibold uppercase tracking-wider text-muted">{title}</div>}
      <div className="flex flex-col divide-y divide-hairline">{children}</div>
      {footer && <div className="border-t border-hairline bg-elevated/40 px-4 py-2.5">{footer}</div>}
    </section>
  );
}

export function SettingRow({ title, description, children, warn }: { title: string; description?: ReactNode; children?: ReactNode; warn?: boolean }) {
  return (
    <div className="flex min-h-12 items-center justify-between gap-6 px-4 py-2.5">
      <div className="flex min-w-0 flex-col gap-0.5">
        <span className={`text-data font-medium ${warn ? "text-warning" : "text-primary"}`}>{title}</span>
        {description && <span className="text-label leading-4 text-muted">{description}</span>}
      </div>
      <div className="flex shrink-0 items-center gap-2">{children}</div>
    </div>
  );
}

export function StatTile({ label, value, tone }: { label: string; value: ReactNode; tone?: "good" | "warn" | "bad" | "info" }) {
  const c = tone === "good" ? "text-long" : tone === "warn" ? "text-warning" : tone === "bad" ? "text-short" : tone === "info" ? "text-info" : "text-primary";
  return (
    <div className="flex flex-col gap-1 rounded-panel border border-hairline bg-panel px-4 py-3">
      <span className="text-label text-muted">{label}</span>
      <span className={`text-nav font-semibold tnum ${c}`}>{value}</span>
    </div>
  );
}
