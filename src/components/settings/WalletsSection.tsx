import { useState } from "react";
import { Copy, Ghost, RefreshCw, ScanEye, Trash2, Usb } from "lucide-react";
import { errorText, ipc } from "../../lib/ipc";
import { shortAddr } from "../../lib/format";
import { t } from "../../lib/i18n";
import { useAccount } from "../../stores/account";
import { useSettings } from "../../stores/settings";
import { useNotices } from "../../stores/notices";
import { ModeIcon } from "../../app/AccountSwitcher";
import { Button, ConfirmButton, NumberInput, Segmented } from "../ui";
import { WalletConnectDialog } from "./WalletConnectDialog";

const MODE_LABEL = { walletConnect: "WalletConnect", apiWallet: "API-Wallet", readOnly: "Nur lesen", phantom: "Phantom", ledger: "Ledger" } as const;

function TextField({ label, value, onChange, placeholder }: { label: string; value: string; onChange: (v: string) => void; placeholder?: string }) {
  return (
    <label className="flex flex-col gap-1">
      <span className="text-label text-muted">{label}</span>
      <input
        value={value}
        placeholder={placeholder}
        onChange={(e) => onChange(e.target.value)}
        spellCheck={false}
        className="h-input rounded-control border border-hairline bg-elevated px-2 text-input text-primary outline-none placeholder:text-muted focus:border-accent"
      />
    </label>
  );
}

export function WalletsSection() {
  const accounts = useAccount((s) => s.accounts);
  const active = useAccount((s) => s.snap.active);
  const settings = useSettings((s) => s.s);
  const save = useSettings((s) => s.save);
  const notify = useNotices((s) => s.push);
  const [watch, setWatch] = useState({ address: "", label: "" });
  const [api, setApi] = useState({ address: "", label: "" });
  const [wcLabel, setWcLabel] = useState("");
  const [wcOpen, setWcOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [phantomWaiting, setPhantomWaiting] = useState(false);
  const [phantomLabel, setPhantomLabel] = useState("");
  const [ledgerLabel, setLedgerLabel] = useState("");
  const [ledgerIndex, setLedgerIndex] = useState("0");
  const [ledgerWaiting, setLedgerWaiting] = useState(false);
  const [ledgerAmount, setLedgerAmount] = useState("");
  const [ledgerAddr, setLedgerAddr] = useState<string | null>(null);
  const [projectId, setProjectId] = useState(settings?.reownProjectId ?? "");
  const hasProject = Boolean(settings?.reownProjectId);

  const run = async (fn: () => Promise<unknown>, ok: string) => {
    setBusy(true);
    try {
      await fn();
      await useAccount.getState().reloadAccounts();
      notify({ level: "success", title: t("Konto"), body: ok });
    } catch (e) {
      notify({ level: "error", title: t("Konto"), body: errorText(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex flex-col gap-6">
      <section className="flex flex-col gap-2">
        <h3 className="text-nav font-semibold">{t("Konten")}</h3>
        {accounts.length === 0 && <p className="text-data text-muted">{t("Noch kein Konto eingerichtet.")}</p>}
        {accounts.map((a) => (
          <div key={a.id} className="flex items-center gap-3 rounded-panel border border-hairline bg-panel px-3 py-2.5 text-data">
            <ModeIcon mode={a.mode} />
            <div className="flex flex-1 flex-col">
              <span className="text-primary">
                {a.label} <span className="text-muted">· {t(MODE_LABEL[a.mode])}</span>
                {active?.account.id === a.id && <span className="ml-2 text-accent">{t("aktiv")}</span>}
              </span>
              <span className="tnum text-secondary">{a.address}</span>
              {a.agentAddress && <span className="tnum text-muted">Agent {shortAddr(a.agentAddress)}</span>}
              {a.subAccounts.length > 0 && <span className="text-muted">{t("{n} Sub-Accounts", { n: a.subAccounts.length })}</span>}
            </div>
            <Button variant="ghost" onClick={() => run(() => ipc.activateAccount(a.id), t("Konto aktiviert"))} disabled={busy}>
              {t("Aktivieren")}
            </Button>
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
        ))}
      </section>

      <section className="flex flex-col gap-3 rounded-panel border border-accent/40 bg-panel p-4">
        <h3 className="flex items-center gap-2 text-nav font-semibold">
          <Ghost size={16} strokeWidth={1.75} className="text-accent" /> Phantom
        </h3>
        <p className="text-data text-secondary">
          {t(
            "LTX öffnet eine lokale Seite im Browser (Chrome, sonst dein Standardbrowser), dort bestätigst du mit der Phantom-Erweiterung. Phantom signiert einmalig die Freigabe eines lokalen Agent-Keys, danach handelt LTX ohne Rückfragen. Voraussetzung: Phantom-Erweiterung mit einem Konto, das eine Ethereum-Adresse hat (reine Solana-Konten gehen nicht). Hinweis: Phantom unterstützt Arbitrum nicht; Einzahlungen über die Arbitrum-Bridge gehen damit nicht, Auszahlungen landen auf Arbitrum.",
          )}
        </p>
        <div className="flex gap-2">
          <TextField label="" value={phantomLabel} onChange={setPhantomLabel} placeholder={t("Bezeichnung (optional)")} />
          {phantomWaiting ? (
            <Button
              variant="outline"
              onClick={() => {
                void ipc.phantomCancel();
                setPhantomWaiting(false);
              }}
            >
              {t("Warte auf Phantom… Abbrechen")}
            </Button>
          ) : (
            <Button
              variant="primary"
              disabled={busy}
              onClick={async () => {
                setPhantomWaiting(true);
                await run(async () => {
                  const a = await ipc.phantomConnect(phantomLabel);
                  await ipc.activateAccount(a.id);
                  setPhantomLabel("");
                }, t("Phantom verbunden"));
                setPhantomWaiting(false);
              }}
            >
              <Ghost size={14} strokeWidth={1.75} /> {t("Mit Phantom verbinden")}
            </Button>
          )}
        </div>
      </section>

      <section className="flex flex-col gap-3 rounded-panel border border-hairline bg-panel p-4">
        <h3 className="flex items-center gap-2 text-nav font-semibold">
          <Usb size={16} strokeWidth={1.75} className="text-accent" /> {t("Ledger per USB")}
        </h3>
        <p className="text-data text-secondary">
          {t(
            "LTX spricht den Ledger direkt per USB an, ohne Ledger Wallet und ohne WalletConnect. Du bestätigst zuerst die Adresse am Gerät, dann einmal die Freigabe des lokalen Agent-Keys. Danach handelt LTX ohne Rückfragen; Auszahlungen und Transfers bestätigst du jedes Mal am Ledger.",
          )}
        </p>
        <ol className="flex list-decimal flex-col gap-0.5 pl-5 text-label text-muted">
          <li>{t("Ledger per USB anschließen, entsperren und die Ethereum-App öffnen.")}</li>
          <li>{t("In der Ethereum-App unter Einstellungen „Blind signing“ einschalten (Hyperliquid-Signaturen erscheinen als Hash).")}</li>
          <li>{t("Ledger Wallet (Ledger Live) schließen, sonst ist das Gerät belegt.")}</li>
          <li>{t("Neue Adresse? Zuerst unten einzahlen (mindestens 5 USDC), sonst lehnt Hyperliquid die Freigabe ab.")}</li>
        </ol>
        <div className="flex flex-wrap items-end gap-2">
          <TextField label="" value={ledgerLabel} onChange={setLedgerLabel} placeholder={t("Bezeichnung (optional)")} />
          <div className="flex flex-col gap-1">
            <span className="text-label text-muted">{t("Konto auf dem Ledger")}</span>
            <Segmented
              className="w-56"
              value={ledgerIndex}
              onChange={(v) => {
                setLedgerIndex(v);
                setLedgerAddr(null);
              }}
              options={["0", "1", "2", "3"].map((i) => ({ id: i, label: `#${Number(i) + 1}` }))}
            />
          </div>
          <Button
            variant="primary"
            disabled={busy || ledgerWaiting}
            onClick={async () => {
              setLedgerWaiting(true);
              notify({ level: "info", title: "Ledger", body: t("Bitte am Ledger zuerst die Adresse, dann die Freigabe bestätigen.") });
              await run(async () => {
                const a = await ipc.ledgerConnect(ledgerLabel, Number(ledgerIndex));
                await ipc.activateAccount(a.id);
                setLedgerLabel("");
              }, t("Ledger verbunden"));
              setLedgerWaiting(false);
            }}
          >
            <Usb size={14} strokeWidth={1.75} /> {ledgerWaiting ? t("Am Ledger bestätigen…") : t("Ledger verbinden")}
          </Button>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button
            variant="outline"
            disabled={busy || ledgerWaiting}
            onClick={async () => {
              setLedgerWaiting(true);
              notify({ level: "info", title: "Ledger", body: t("Adresse wird am Ledger angezeigt. Bitte dort vergleichen und bestätigen.") });
              try {
                setLedgerAddr(await ipc.ledgerAddress(Number(ledgerIndex)));
              } catch (e) {
                notify({ level: "error", title: "Ledger", body: errorText(e) });
              } finally {
                setLedgerWaiting(false);
              }
            }}
          >
            <ScanEye size={14} strokeWidth={1.75} /> {t("Adresse anzeigen")}
          </Button>
          {ledgerAddr && (
            <>
              <code className="rounded-control bg-elevated px-2 py-1 text-label tnum text-primary">{ledgerAddr}</code>
              <Button
                variant="ghost"
                title={t("Adresse kopieren")}
                onClick={() => void navigator.clipboard.writeText(ledgerAddr).then(() => notify({ level: "success", title: "Ledger", body: t("Adresse kopiert") }))}
              >
                <Copy size={13} />
              </Button>
            </>
          )}
        </div>
        {ledgerAddr && (
          <span className="text-label text-muted">
            {t(
              "Diese Adresse ist dein Hyperliquid-Konto und zugleich deine Arbitrum-Adresse. Von deiner Börse oder Wallet USDC und etwas ETH mit dem Netz „Arbitrum One“ hierhin senden, dann unten einzahlen.",
            )}
          </span>
        )}
        <div className="flex flex-col gap-2 rounded-control border border-hairline bg-elevated/40 p-3">
          <span className="text-data font-medium text-primary">{t("Einzahlen vom Ledger")}</span>
          <span className="text-label text-muted">
            {t(
              "Schickt USDC von deiner Ledger-Adresse auf Arbitrum an die Hyperliquid-Bridge; gutgeschrieben wird dieselbe Adresse, meist in unter einer Minute. Auf Arbitrum brauchst du USDC und etwas ETH für die Netzwerkgebühr (Bruchteile eines Cents). Unter 5 USDC geht verloren und wird deshalb abgelehnt.",
            )}
          </span>
          <div className="flex items-end gap-2">
            <NumberInput className="w-40" value={ledgerAmount} onChange={setLedgerAmount} suffix="USDC" />
            <ConfirmButton
              variant="outline"
              disabled={busy || ledgerWaiting || !(Number(ledgerAmount) >= 5)}
              confirmLabel={t("{amount} USDC einzahlen?", { amount: ledgerAmount })}
              onConfirm={async () => {
                setLedgerWaiting(true);
                notify({ level: "info", title: t("Einzahlung"), body: t("Bitte am Ledger prüfen und bestätigen.") });
                try {
                  const msg = await ipc.ledgerDeposit(Number(ledgerIndex), ledgerAmount);
                  notify({ level: "success", title: t("Einzahlung"), body: msg });
                  setLedgerAmount("");
                } catch (e) {
                  notify({ level: "error", title: t("Einzahlung"), body: errorText(e) });
                } finally {
                  setLedgerWaiting(false);
                }
              }}
            >
              {t("Einzahlen")}
            </ConfirmButton>
          </div>
        </div>
      </section>

      <section className={`flex flex-col gap-3 rounded-panel border border-hairline bg-panel p-4 ${hasProject ? "" : "opacity-60"}`}>
        <h3 className="text-nav font-semibold">A · WalletConnect</h3>
        <p className="text-data text-secondary">
          {t(
            "Wallet per QR-Code verbinden. LTX erzeugt lokal einen Agent-Key und lässt ihn vom Hauptkonto freigeben. Danach signiert LTX Orders ohne Rückfrage. Auch Transfers, Auszahlungen und Staking sind möglich.",
          )}
        </p>
        <TextField label={t("Reown-Project-ID")} value={projectId} onChange={setProjectId} placeholder={t("Aus dem Reown-Dashboard")} />
        <div className="flex gap-2">
          <Button variant="outline" onClick={() => save({ reownProjectId: projectId.trim() || null })}>
            {t("Project-ID speichern")}
          </Button>
          <TextField label="" value={wcLabel} onChange={setWcLabel} placeholder={t("Bezeichnung (optional)")} />
          <Button variant="primary" disabled={!hasProject} title={hasProject ? undefined : t("Erst eine Reown-Project-ID speichern")} onClick={() => setWcOpen(true)}>
            {t("Wallet verbinden")}
          </Button>
        </div>
      </section>

      <section className="flex flex-col gap-3 rounded-panel border border-hairline bg-panel p-4">
        <h3 className="text-nav font-semibold">B · {t("API-Wallet importieren")}</h3>
        <p className="text-data text-secondary">
          {t(
            "Auf app.hyperliquid.xyz unter „API\" eine API-Wallet anlegen und deren Private Key in die Zwischenablage kopieren. LTX liest ihn direkt aus der Zwischenablage in die macOS-Keychain und leert die Zwischenablage danach. Der Key wird nie angezeigt.",
          )}
        </p>
        <div className="grid grid-cols-2 gap-2">
          <TextField label={t("Adresse des Hauptkontos")} value={api.address} onChange={(v) => setApi({ ...api, address: v })} placeholder="0x…" />
          <TextField label={t("Bezeichnung")} value={api.label} onChange={(v) => setApi({ ...api, label: v })} placeholder="optional" />
        </div>
        <Button
          variant="primary"
          disabled={busy || !api.address}
          onClick={() =>
            run(async () => {
              const a = await ipc.importApiWallet(api.address, api.label);
              await ipc.activateAccount(a.id);
              setApi({ address: "", label: "" });
            }, t("API-Wallet importiert"))
          }
        >
          {t("Key aus Zwischenablage importieren")}
        </Button>
      </section>

      <section className="flex flex-col gap-3 rounded-panel border border-hairline bg-panel p-4">
        <h3 className="text-nav font-semibold">C · {t("Nur lesen")}</h3>
        <p className="text-data text-secondary">{t("Eine Adresse beobachten, ohne handeln zu können.")}</p>
        <div className="grid grid-cols-2 gap-2">
          <TextField label={t("Adresse")} value={watch.address} onChange={(v) => setWatch({ ...watch, address: v })} placeholder="0x…" />
          <TextField label={t("Bezeichnung")} value={watch.label} onChange={(v) => setWatch({ ...watch, label: v })} placeholder="optional" />
        </div>
        <Button
          variant="outline"
          disabled={busy || !watch.address}
          onClick={() =>
            run(async () => {
              const a = await ipc.addWatchAccount(watch.address, watch.label);
              await ipc.activateAccount(a.id);
              setWatch({ address: "", label: "" });
            }, t("Adresse hinzugefügt"))
          }
        >
          {t("Beobachten")}
        </Button>
      </section>
      {wcOpen && settings?.reownProjectId && (
        <WalletConnectDialog projectId={settings.reownProjectId} label={wcLabel} onClose={() => setWcOpen(false)} />
      )}
    </div>
  );
}
