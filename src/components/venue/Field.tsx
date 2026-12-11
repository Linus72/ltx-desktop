import type { ReactNode } from "react";

export function TextField({
  label,
  value,
  onChange,
  placeholder,
  type = "text",
  list,
  className = "",
}: {
  label: ReactNode;
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  type?: string;
  list?: string;
  className?: string;
}) {
  return (
    <label className={`flex h-input items-center gap-2 rounded-control border border-hairline bg-elevated px-2 focus-within:border-accent ${className}`}>
      <span className="shrink-0 text-label text-muted">{label}</span>
      <input
        type={type}
        list={list}
        value={value}
        placeholder={placeholder}
        onChange={(e) => onChange(e.target.value)}
        className="min-w-0 flex-1 bg-transparent text-right text-input outline-none placeholder:text-muted"
      />
    </label>
  );
}
