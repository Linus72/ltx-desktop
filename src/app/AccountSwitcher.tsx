import { useEffect, useRef, useState } from "react";
import { ChevronDown, Eye, Ghost, KeyRound, Link2, Plus, Usb } from "lucide-react";
import type { AccountInfo, WalletMode } from "../bindings";
import { ipc, errorText } from "../lib/ipc";
import { fmtNum, shortAddr } from "../lib/format";
import { useAccount } from "../stores/account";
import { useNav } from "../stores/nav";
import { useNotices } from "../stores/notices";
import { t } from "../lib/i18n";

export function ModeIcon({ mode }: { mode: WalletMode }) {
  const p = { size: 14, strokeWidth: 1.75 };
  if (mode === "walletConnect") return <Link2 {...p} />;
  if (mode === "phantom") return <Ghost {...p} />;
  if (mode === "ledger") return <Usb {...p} />;
  if (mode === "apiWallet") return <KeyRound {...p} />;
  return <Eye {...p} />;
}

export function Avatar({ address, size = 18 }: { address: string; size?: number }) {
  let h = 0;
  for (const ch of address.toLowerCase()) h = (h * 33 + ch.charCodeAt(0)) % 3600;
  const a = h % 360;
  const b = (a + 70 + (h % 90)) % 360;
  return (
    <span
      aria-hidden
      className="inline-block shrink-0 rounded-full"
      style={{ width: size, height: size, background: `linear-gradient(135deg, hsl(${a} 80% 60%), hsl(${b} 75% 45%))` }}
    />
  );
}

export function AccountSwitcher() {
  const accounts = useAccount((s) => s.accounts);
  const snap = useAccount((s) => s.snap);
  const go = useNav((s) => s.go);
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const active = snap.active;

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => !box.current?.contains(e.target as Node) && setOpen(false);
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, [open]);

  const activate = async (a: AccountInfo, sub?: string) => {
    setOpen(false);
    try {
      await ipc.activateAccount(a.id, sub ?? null);
    } catch (e) {
      useNotices.getState().push({ level: "error", title: t("Konto"), body: errorText(e) });
    }
  };

  if (!active && accounts.length === 0) {
    return (
      <button
        onClick={() => go("settings")}
        className="flex h-7 items-center gap-1.5 rounded-control bg-accent px-3 text-data font-semibold text-accent-on hover:opacity-90"
      >
        <Plus size={14} strokeWidth={2} /> {t("Wallet verbinden")}
      </button>
    );
  }

  return (
    <div ref={box} className="relative">
      <button
        onClick={() => setOpen((o) => !o)}
        className={`flex h-7 items-center gap-2 rounded-full border pl-1 pr-2 text-data hover:bg-hover ${
          open ? "border-strong bg-hover" : "border-hairline"
        }`}
      >
        {active ? (
          <>
            <Avatar address={active.user} />
            <span className="max-w-[110px] truncate text-primary">{active.account.label}</span>
            {active.subAccount && <span className="rounded-control bg-elevated px-1 text-label text-secondary">Sub</span>}
            <span className="tnum text-secondary">${fmtNum(snap.summary.totalValue, 2)}</span>
          </>
        ) : (
          <span className="pl-1 text-secondary">{t("Konto wählen")}</span>
        )}
        <ChevronDown size={13} strokeWidth={1.75} className="text-muted" />
      </button>
      {open && (
        <div className="absolute right-0 top-8 z-50 w-80 rounded-panel border border-strong bg-elevated py-1">
          {accounts.length === 0 && <div className="px-3 py-2 text-data text-muted">{t("Noch keine Konten")}</div>}
          {accounts.map((a) => (
            <div key={a.id}>
              <button
                onClick={() => activate(a)}
                className={`flex h-row w-full items-center gap-2 px-3 text-data hover:bg-hover ${
                  active?.account.id === a.id && !active.subAccount ? "text-primary" : "text-secondary"
                }`}
              >
                <ModeIcon mode={a.mode} />
                <span className="flex-1 truncate text-left">{a.label}</span>
                <span className="tnum text-muted">{shortAddr(a.address)}</span>
              </button>
              {a.subAccounts.map((s) => (
                <button
                  key={s.address}
                  onClick={() => activate(a, s.address)}
                  className={`flex h-row w-full items-center gap-2 pl-8 pr-3 text-data hover:bg-hover ${
                    active?.subAccount === s.address ? "text-primary" : "text-secondary"
                  }`}
                >
                  <span className="flex-1 truncate text-left">{s.name}</span>
                  <span className="tnum text-muted">{shortAddr(s.address)}</span>
                </button>
              ))}
            </div>
          ))}
          <div className="my-1 h-px bg-hairline" />
          <button
            onClick={() => {
              setOpen(false);
              go("settings");
            }}
            className="flex h-row w-full items-center gap-2 px-3 text-data text-secondary hover:bg-hover hover:text-primary"
          >
            <Plus size={14} strokeWidth={1.75} /> {t("Konto hinzufügen")}
          </button>
          {active && (
            <button
              onClick={() => {
                setOpen(false);
                void ipc.deactivateAccount();
              }}
              className="flex h-row w-full items-center gap-2 px-3 text-data text-secondary hover:bg-hover hover:text-primary"
            >
              {t("Abmelden")}
            </button>
          )}
        </div>
      )}
    </div>
  );
}
