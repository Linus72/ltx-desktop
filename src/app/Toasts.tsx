import { X } from "lucide-react";
import { useNotices } from "../stores/notices";
import { t } from "../lib/i18n";

const COLOR = { info: "border-info", success: "border-long", warning: "border-warning", error: "border-short" } as const;

export function Toasts() {
  const toasts = useNotices((s) => s.toasts);
  const dismiss = useNotices((s) => s.dismiss);
  return (
    <div className="pointer-events-none fixed bottom-8 right-3 z-[200] flex w-80 flex-col gap-2" aria-live="polite">
      {toasts.map((n) => (
        <div
          key={n.id}
          role={n.level === "error" ? "alert" : "status"}
          className={`pointer-events-auto flex gap-2 rounded-panel border-l-2 bg-elevated p-3 text-data ${COLOR[n.level]}`}
        >
          <div className="flex flex-1 flex-col gap-0.5">
            <span className="font-medium text-primary">{n.title}</span>
            <span className="break-words text-secondary">{n.body}</span>
          </div>
          <button onClick={() => dismiss(n.id)} aria-label={t("Schließen")} className="self-start text-muted hover:text-primary">
            <X size={14} strokeWidth={1.75} />
          </button>
        </div>
      ))}
    </div>
  );
}
