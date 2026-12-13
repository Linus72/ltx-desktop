import type { ReactNode } from "react";
import { BadgeCheck } from "lucide-react";
import { t } from "../../lib/i18n";
import { useLicensed } from "../../stores/license";
import { useNav } from "../../stores/nav";
import { Button } from "../ui";

export function ProLocked({ what, compact }: { what: string; compact?: boolean }) {
  const open = () => useNav.getState().goSettings("license");
  if (compact) {
    return (
      <div className="flex items-center justify-between gap-3 rounded-control border border-hairline bg-elevated/40 px-3 py-2 text-label text-muted">
        <span className="flex items-center gap-1.5">
          <BadgeCheck size={14} className="text-accent" />
          {t("{what} mit LTX Pro", { what })}
        </span>
        <button className="text-accent hover:underline" onClick={open}>
          {t("Lizenz")}
        </button>
      </div>
    );
  }
  return (
    <div className="flex h-full min-h-64 items-center justify-center p-6">
      <div className="flex max-w-md flex-col items-center gap-3 rounded-panel border border-hairline bg-panel px-8 py-7 text-center fade-in">
        <span className="flex size-10 items-center justify-center rounded-panel bg-elevated text-accent">
          <BadgeCheck size={20} strokeWidth={1.75} />
        </span>
        <h2 className="text-[16px] font-semibold text-primary">{t("{what} gehört zu LTX Pro", { what })}</h2>
        <p className="text-data leading-5 text-secondary">{t("Mit einer gültigen Pro-Lizenz wird diese Funktion freigeschaltet. Die Lizenz wird lokal geprüft, ohne Server.")}</p>
        <Button variant="primary" onClick={open}>
          {t("Lizenz einrichten")}
        </Button>
      </div>
    </div>
  );
}

export function ProGate({ what, children }: { what: string; children: ReactNode }) {
  const ok = useLicensed();
  return ok ? <>{children}</> : <ProLocked what={what} />;
}
