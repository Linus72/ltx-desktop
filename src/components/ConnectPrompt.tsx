import { Wallet } from "lucide-react";
import { t } from "../lib/i18n";
import { useNav } from "../stores/nav";

export function ConnectPrompt({ compact = false }: { compact?: boolean }) {
  const goSettings = useNav((s) => s.goSettings);
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-3 p-6 text-center fade-in">
      <span className="flex size-11 items-center justify-center rounded-panel bg-accent/10 text-accent glow-accent">
        <Wallet size={20} strokeWidth={1.75} />
      </span>
      <div className="flex flex-col items-center gap-1">
        <span className="text-nav font-semibold text-primary">{t("Kein Konto verbunden")}</span>
        {!compact && (
          <span className="max-w-sm text-data text-muted">
            {t("Verbinde Ledger, Phantom, WalletConnect oder eine API-Wallet, um Positionen, Orders und Guthaben zu sehen.")}
          </span>
        )}
      </div>
      <button
        onClick={() => goSettings("wallets")}
        className="flex h-8 items-center gap-1.5 rounded-control bg-accent px-4 text-data font-semibold text-accent-on transition-opacity hover:opacity-90"
      >
        <Wallet size={14} strokeWidth={2} /> {t("Wallet verbinden")}
      </button>
    </div>
  );
}
