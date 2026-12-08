import { forwardRef, useEffect, useRef, useState, type ReactNode } from "react";
import { Inbox, X } from "lucide-react";
import { t } from "../lib/i18n";

const DEC = /^\d*\.?\d*$/;

function bumpLast(v: string, dir: 1 | -1): string {
  const dp = v.includes(".") ? v.length - v.indexOf(".") - 1 : 0;
  const digits = v.replace(".", "");
  let n = BigInt(digits || "0") + BigInt(dir);
  if (n < 0n) n = 0n;
  const s = n.toString().padStart(dp + 1, "0");
  return dp ? `${s.slice(0, s.length - dp)}.${s.slice(s.length - dp)}` : s;
}

interface NumProps {
  label?: string;
  value: string;
  onChange: (v: string) => void;
  suffix?: ReactNode;
  placeholder?: string;
  disabled?: boolean;
  rounded?: string | null;
  id?: string;
  className?: string;
}

export const NumberInput = forwardRef<HTMLInputElement, NumProps>(function NumberInput(
  { label, value, onChange, suffix, placeholder, disabled, rounded, id, className = "" },
  ref,
) {
  const differs = rounded != null && value !== "" && rounded !== value;
  return (
    <label className={`flex flex-col gap-1 ${className}`}>
      <div className="flex h-input items-center gap-2 rounded-control border border-hairline bg-elevated px-2 focus-within:border-accent">
        {label && <span className="shrink-0 text-label text-muted">{label}</span>}
        <input
          id={id}
          ref={ref}
          inputMode="decimal"
          disabled={disabled}
          value={value}
          placeholder={placeholder}
          onChange={(e) => {
            const v = e.target.value.replace(",", ".");
            if (DEC.test(v)) onChange(v);
          }}
          onKeyDown={(e) => {
            if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
            if (!value || !DEC.test(value)) return;
            e.preventDefault();
            onChange(bumpLast(value, e.key === "ArrowUp" ? 1 : -1));
          }}
          className="min-w-0 flex-1 bg-transparent text-right text-input tnum outline-none placeholder:text-muted disabled:text-muted"
        />
        {suffix && <span className="shrink-0 text-label text-secondary">{suffix}</span>}
      </div>
      {differs && <span className="text-right text-label text-warning tnum">{t("gerundet: {value}", { value: rounded ?? "" })}</span>}
    </label>
  );
});

export function Segmented<T extends string>({
  options,
  value,
  onChange,
  className = "",
}: {
  options: { id: T; label: string; disabled?: boolean }[];
  value: T;
  onChange: (v: T) => void;
  className?: string;
}) {
  return (
    <div className={`flex h-input rounded-control bg-elevated p-0.5 ${className}`} role="radiogroup">
      {options.map((o) => (
        <button
          key={o.id}
          role="radio"
          aria-checked={value === o.id}
          disabled={o.disabled}
          onClick={() => onChange(o.id)}
          className={`flex-1 rounded-control text-data ${
            value === o.id ? "bg-hover text-primary" : "text-secondary hover:text-primary"
          } disabled:text-muted`}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function Checkbox({
  checked,
  onChange,
  label,
  disabled,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  label: ReactNode;
  disabled?: boolean;
}) {
  return (
    <label className={`flex items-center gap-2 text-data ${disabled ? "text-muted" : "text-secondary"}`}>
      <input
        type="checkbox"
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
        className="size-3.5 accent-(--color-accent)"
      />
      {label}
    </label>
  );
}

type BtnVariant = "primary" | "long" | "short" | "ghost" | "outline" | "danger";

export function Button({
  children,
  variant = "outline",
  className = "",
  ...rest
}: React.ButtonHTMLAttributes<HTMLButtonElement> & { variant?: BtnVariant }) {
  const v: Record<BtnVariant, string> = {
    primary: "bg-accent text-accent-on hover:opacity-90",
    long: "bg-long text-on-trade font-semibold hover:opacity-90",
    short: "bg-short text-on-trade font-semibold hover:opacity-90",
    ghost: "text-secondary hover:bg-hover hover:text-primary",
    outline: "border border-strong text-primary hover:bg-hover",
    danger: "border border-short/50 text-short hover:bg-short/10",
  };
  return (
    <button
      {...rest}
      className={`flex h-button items-center justify-center gap-1.5 rounded-control px-3 text-data font-medium disabled:cursor-not-allowed disabled:opacity-40 ${v[variant]} ${className}`}
    >
      {children}
    </button>
  );
}

export function Row({ label, value, className = "" }: { label: ReactNode; value: ReactNode; className?: string }) {
  return (
    <div className={`flex items-center justify-between text-data ${className}`}>
      <span className="text-muted">{label}</span>
      <span className="tnum text-primary">{value}</span>
    </div>
  );
}

export function Empty({ children, icon: Icon = Inbox }: { children: ReactNode; icon?: typeof Inbox }) {
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-2 p-6 text-data text-muted">
      <Icon size={20} strokeWidth={1.5} className="opacity-60" />
      {children}
    </div>
  );
}

export function Dialog({
  title,
  children,
  onClose,
  width = 380,
}: {
  title: string;
  children: ReactNode;
  onClose: () => void;
  width?: number;
}) {
  const box = useRef<HTMLDivElement>(null);
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    const focusables = () =>
      Array.from(box.current?.querySelectorAll<HTMLElement>("button,input,select,textarea,[tabindex]:not([tabindex='-1'])") ?? []).filter(
        (el) => !el.hasAttribute("disabled"),
      );
    const auto = box.current?.querySelector<HTMLElement>("[autofocus]") ?? focusables().find((el) => el.tagName !== "BUTTON") ?? focusables()[1];
    auto?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        closeRef.current();
      } else if (e.key === "Tab") {
        const f = focusables();
        if (!f.length) return;
        const first = f[0]!;
        const last = f[f.length - 1]!;
        if (e.shiftKey && document.activeElement === first) {
          e.preventDefault();
          last.focus();
        } else if (!e.shiftKey && document.activeElement === last) {
          e.preventDefault();
          first.focus();
        }
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      prev?.focus?.();
    };
  }, []);
  return (
    <div
      className="fixed inset-0 z-[100] flex items-center justify-center bg-base/70"
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <div ref={box} role="dialog" aria-modal="true" aria-label={title} style={{ width, maxWidth: "calc(100vw - 32px)" }} className="flex flex-col rounded-panel border border-strong bg-elevated">
        <div className="flex h-10 items-center justify-between px-4 hairline-b">
          <span className="text-nav font-semibold">{title}</span>
          <button onClick={onClose} aria-label={t("Schließen")} className="text-secondary hover:text-primary">
            <X size={16} strokeWidth={1.75} />
          </button>
        </div>
        <div className="flex flex-col gap-3 p-4">{children}</div>
      </div>
    </div>
  );
}

export function ConfirmButton({
  children,
  confirmLabel = t("Wirklich?"),
  onConfirm,
  variant = "ghost",
  className = "",
  disabled,
  title,
}: {
  children: ReactNode;
  confirmLabel?: string;
  onConfirm: () => void;
  variant?: BtnVariant;
  className?: string;
  disabled?: boolean;
  title?: string;
}) {
  const [armed, setArmed] = useState(false);
  useEffect(() => {
    if (!armed) return;
    const t = setTimeout(() => setArmed(false), 3000);
    return () => clearTimeout(t);
  }, [armed]);
  return (
    <Button
      variant={armed ? "short" : variant}
      className={className}
      disabled={disabled}
      title={title}
      onClick={() => {
        if (armed) {
          setArmed(false);
          onConfirm();
        } else setArmed(true);
      }}
    >
      {armed ? confirmLabel : children}
    </Button>
  );
}
