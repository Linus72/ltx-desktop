import { useState } from "react";
import { Check, Copy, KeyRound, PenLine, RefreshCw, Trash2, Wallet, X, Zap } from "lucide-react";
import type { AccountInfo, WalletMode } from "../../bindings";
import { ipc } from "../../lib/ipc";
import { shortAddr } from "../../lib/format";
import { t } from "../../lib/i18n";
import { useAccount } from "../../stores/account";
import { useConnection } from "../../stores/connection";
import { ModeIcon } from "../../app/AccountSwitcher";
import { Button, ConfirmButton } from "../ui";
import { Caps, METHODS, MODE_LABEL, MethodGuide, useAccountRun } from "./WalletGuides";

let lastMethod: WalletMode = "phantom";

function Badge({ children, tone = "muted" }: { children: string; tone?: "muted" | "accent" | "warn" | "info" }) {
  const c = {
    muted: "bg-elevated text-secondary",
    accent: "bg-accent/15 text-accent",
    warn: "bg-warning/15 text-warning",
    info: "bg-info/15 text-info",
  }[tone];
  return <span className={`rounded-full px-1.5 py-px text-[10px] font-medium uppercase tracking-wide ${c}`}>{children}</span>;
}

function AccountCard({ a, active }: { a: AccountInfo; active: boolean }) {
  const { busy, run, notify } = useAccountRun();
  return (
    <div className={`flex flex-col gap-2 rounded-panel border bg-panel p-3.5 ${active ? "border-accent/50" : "border-hairline"}`}>
      <div className="flex items-center gap-3">
        <span className={`flex size-9 shrink-0 items-center justify-center rounded-control ${active ? "bg-accent/15 text-accent" : "bg-elevated text-secondary"}`}>
          <ModeIcon mode={a.mode} />
        </span>
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <div className="flex flex-wrap items-center gap-1.5">
            <span className="truncate text-data font-semibold text-primary">{a.label}</span>
            <Badge>{t(MODE_LABEL[a.mode])}</Badge>
            <Badge tone={a.network === "mainnet" ? "warn" : "info"}>{a.network === "mainnet" ? "Mainnet" : "Testnet"}</Badge>
            {active && <Badge tone="accent">{t("Aktiv")}</Badge>}
          </div>
          <span className="flex items-center gap-1 text-label tnum text-secondary">
            {a.address}
            <button
              title={t("Adresse kopieren")}
              aria-label={t("Adresse kopieren")}
              className="rounded p-0.5 text-muted hover:bg-hover hover:text-primary"
              onClick={() => void navigator.clipboard.writeText(a.address).then(() => notify({ level: "success", title: t("Konto"), body: t("Adresse kopiert") }))}
            >
              <Copy size={11} />
            </button>
          </span>
        </div>
        {!active && (
          <Button variant="outline" onClick={() => run(() => ipc.activateAccount(a.id), t("Konto aktiviert"))} disabled={busy}>
            {t("Aktivieren")}
          </Button>
        )}
        <Button
          variant="ghost"
          aria-label={t("Sub-Accounts laden")}
          title={t("Sub-Accounts laden")}
          onClick={() => run(() => ipc.refreshSubAccounts(a.id), t("Sub-Accounts aktualisiert"))}
          disabled={busy}
        >
          <RefreshCw size={14} strokeWidth={1.75} />
        </Button>
        <ConfirmButton
          title={t("Konto entfernen (löscht auch den Agent-Key aus der Keychain)")}
          confirmLabel={t("Entfernen?")}
          onConfirm={() => run(() => ipc.removeAccount(a.id), t("Konto entfernt"))}
          disabled={busy}
        >
          <Trash2 size={14} strokeWidth={1.75} />
        </ConfirmButton>
      </div>
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1 pl-12">
        <Caps mode={a.mode} inline />
        {a.agentAddress && (
          <span className="flex items-center gap-1 text-label text-muted" title={t("Lokaler Schlüssel, mit dem LTX Orders signiert. Er liegt in der macOS-Keychain.")}>
            <KeyRound size={11} strokeWidth={2} />
            {t("Agent {addr} in der Keychain", { addr: shortAddr(a.agentAddress) })}
          </span>
        )}
        {a.subAccounts.length > 0 && <span className="text-label text-muted">{t("{n} Sub-Accounts", { n: a.subAccounts.length })}</span>}
      </div>
    </div>
  );
}

function Accounts() {
  const accounts = useAccount((s) => s.accounts);
  const activeId = useAccount((s) => s.snap.active?.account.id);
  const net = useConnection((s) => s.network);
  const netName = net === "mainnet" ? "Mainnet" : "Testnet";
  return (
    <section className="flex flex-col gap-2">
      <div className="flex items-baseline justify-between gap-3">
        <h3 className="text-nav font-semibold">{t("Deine Konten im {net}", { net: netName })}</h3>
        <span className="text-label text-muted">{t("Konten gelten pro Netz und werden beim Wechsel getrennt geführt.")}</span>
      </div>
      {accounts.length === 0 ? (
        <div className="flex items-center gap-3 rounded-panel border border-dashed border-strong bg-panel px-4 py-4">
          <span className="flex size-9 shrink-0 items-center justify-center rounded-control bg-accent/10 text-accent">
            <Wallet size={16} strokeWidth={1.75} />
          </span>
          <div className="flex flex-col gap-0.5">
            <span className="text-data font-medium text-primary">{t("Noch kein Konto eingerichtet.")}</span>
            <span className="text-label text-muted">{t("Wähle unten eine Verbindungsart. Jede Art führt dich Schritt für Schritt durch die Einrichtung.")}</span>
          </div>
        </div>
      ) : (
        accounts.map((a) => <AccountCard key={a.id} a={a} active={activeId === a.id} />)
      )}
    </section>
  );
}

function HowItWorks() {
  const steps = [
    [KeyRound, t("LTX erzeugt einen Agent-Key"), t("Ein eigener Schlüssel nur für LTX. Er liegt in der macOS-Keychain und verlässt deinen Mac nie.")],
    [PenLine, t("Deine Wallet gibt ihn einmal frei"), t("Du signierst einmal „Approve Agent“. Der Schlüssel deiner Wallet bleibt dabei in der Wallet.")],
    [Zap, t("LTX handelt ohne Rückfragen"), t("Orders setzen, ändern und stornieren signiert LTX selbst, ohne Pop-up und in Millisekunden.")],
  ] as const;
  return (
    <section className="flex flex-col gap-4 rounded-panel border border-hairline bg-panel p-4">
      <h3 className="text-nav font-semibold">{t("So funktioniert die Verbindung")}</h3>
      <div className="grid grid-cols-3 gap-3">
        {steps.map(([Icon, title, body], i) => (
          <div key={title} className="flex flex-col gap-1.5 rounded-control bg-elevated/50 p-3">
            <span className="flex items-center gap-2">
              <span className="flex size-6 items-center justify-center rounded-full bg-accent/15 text-accent">
                <Icon size={13} strokeWidth={2} />
              </span>
              <span className="text-label text-muted tnum">{i + 1}</span>
            </span>
            <span className="text-data font-medium text-primary">{title}</span>
            <span className="text-label leading-4 text-secondary">{body}</span>
          </div>
        ))}
      </div>
      <div className="grid grid-cols-2 gap-3">
        <div className="flex flex-col gap-1.5">
          <span className="text-label font-semibold uppercase tracking-wider text-muted">{t("Der Agent darf")}</span>
          {[t("Orders setzen, ändern und stornieren"), t("Hebel und Margin-Modus ändern"), t("TP/SL, TWAP und den Dead-Man-Switch nutzen")].map((x) => (
            <span key={x} className="flex items-start gap-2 text-data text-secondary">
              <Check size={14} strokeWidth={2.25} className="mt-[3px] shrink-0 text-long" />
              {x}
            </span>
          ))}
        </div>
        <div className="flex flex-col gap-1.5">
          <span className="text-label font-semibold uppercase tracking-wider text-muted">{t("Der Agent darf nicht")}</span>
          {[t("Geld auszahlen"), t("USDC an andere Adressen senden oder zwischen Spot und Perps umbuchen"), t("Weitere Agents freigeben")].map((x) => (
            <span key={x} className="flex items-start gap-2 text-data text-secondary">
              <X size={14} strokeWidth={2.25} className="mt-[3px] shrink-0 text-short" />
              {x}
            </span>
          ))}
        </div>
      </div>
      <p className="text-label leading-4 text-muted">
        {t("Dafür fragt LTX jedes Mal deine Wallet oder den Ledger. Mit einer API-Wallet oder im Modus „Nur lesen“ geht das in LTX gar nicht.")}
      </p>
    </section>
  );
}

function Picker({ value, onChange }: { value: WalletMode; onChange: (m: WalletMode) => void }) {
  return (
    <div role="radiogroup" aria-label={t("Verbindungsart")} className="grid grid-cols-5 gap-2">
      {METHODS.map(({ id, icon: Icon, tag, blurb }) => {
        const on = value === id;
        return (
          <button
            key={id}
            role="radio"
            aria-checked={on}
            onClick={() => onChange(id)}
            className={`flex flex-col gap-2 rounded-panel border p-3 text-left transition-colors ${
              on ? "border-accent bg-accent/[0.06]" : "border-hairline bg-panel hover:border-strong"
            }`}
          >
            <span className={`flex size-7 items-center justify-center rounded-control ${on ? "bg-accent/15 text-accent" : "bg-elevated text-secondary"}`}>
              <Icon size={15} strokeWidth={1.75} />
            </span>
            <span className="text-data font-semibold text-primary">{t(MODE_LABEL[id])}</span>
            <span className={`w-fit rounded-full px-1.5 py-px text-[10px] font-medium ${on ? "bg-accent/15 text-accent" : "bg-elevated text-secondary"}`}>{t(tag)}</span>
            <span className="text-label leading-4 text-muted">{t(blurb)}</span>
            <span className="mt-auto pt-1">
              <Caps mode={id} />
            </span>
          </button>
        );
      })}
    </div>
  );
}

function GoodToKnow() {
  const items = [
    t("Das Konto muss auf Hyperliquid existieren. Eine neue Adresse braucht zuerst eine Einzahlung von mindestens 5 USDC, sonst lehnt Hyperliquid die Freigabe ab."),
    t("Konten gelten pro Netz. Ein Konto aus dem Testnet verbindest du im Mainnet noch einmal neu."),
    t("LTX nutzt pro Hauptkonto einen Agent namens „LTX“. Verbindest du dasselbe Konto erneut, etwa auf einem zweiten Mac, ersetzt die neue Freigabe die alte."),
    t("Hat das Konto kein Guthaben mehr, entfernt Hyperliquid die Freigabe. Dann einfach neu verbinden."),
    t("„Entfernen“ löscht den Agent-Key aus der Keychain. Ohne den Key kann niemand mehr mit dieser Freigabe handeln."),
    t("Gib die Seed-Phrase oder den Private Key deiner Wallet nie ein, auch nicht in LTX. Keine Verbindungsart braucht sie."),
  ];
  return (
    <section className="flex flex-col gap-2 rounded-panel border border-hairline bg-panel p-4">
      <h3 className="text-nav font-semibold">{t("Gut zu wissen, egal welche Art")}</h3>
      <ul className="flex list-disc flex-col gap-1.5 pl-5 text-data leading-5 text-secondary marker:text-muted">
        {items.map((x) => (
          <li key={x}>{x}</li>
        ))}
      </ul>
    </section>
  );
}

export function WalletsSection() {
  const [method, setMethod] = useState<WalletMode>(lastMethod);
  const pick = (m: WalletMode) => {
    lastMethod = m;
    setMethod(m);
  };
  const Icon = METHODS.find((m) => m.id === method)?.icon ?? Wallet;
  return (
    <div className="flex flex-col gap-6">
      <Accounts />
      <HowItWorks />
      <section className="flex flex-col gap-3">
        <div className="flex flex-col gap-0.5">
          <h3 className="text-nav font-semibold">{t("Neues Konto verbinden")}</h3>
          <span className="text-label text-muted">{t("Wähle, wie du dich anmelden willst. Du kannst mehrere Konten einrichten und oben rechts zwischen ihnen wechseln.")}</span>
        </div>
        <Picker value={method} onChange={pick} />
        <div className="flex flex-col gap-4 rounded-panel border border-hairline bg-panel p-4">
          <h4 className="flex items-center gap-2 text-nav font-semibold">
            <Icon size={16} strokeWidth={1.75} className="text-accent" />
            {method === "readOnly"
              ? t("Adresse beobachten")
              : method === "apiWallet"
                ? t("API-Wallet importieren")
                : t("Mit {name} verbinden", { name: MODE_LABEL[method] })}
          </h4>
          <MethodGuide key={method} mode={method} />
        </div>
      </section>
      <GoodToKnow />
    </div>
  );
}
