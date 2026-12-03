import { useState, type ReactNode } from "react";
import { Check, ChevronRight, CircleCheck, Copy, Eye, Ghost, Info, KeyRound, Link2, ScanEye, Usb, X, type LucideIcon } from "lucide-react";
import type { WalletMode } from "../../bindings";
import { errorText, ipc } from "../../lib/ipc";
import { t } from "../../lib/i18n";
import { useAccount } from "../../stores/account";
import { useConnection } from "../../stores/connection";
import { useNotices } from "../../stores/notices";
import { useSettings } from "../../stores/settings";
import { Button, ConfirmButton, NumberInput, Segmented } from "../ui";
import { WalletConnectDialog } from "./WalletConnectDialog";

export const MODE_LABEL: Record<WalletMode, string> = {
  walletConnect: "WalletConnect",
  apiWallet: "API-Wallet",
  readOnly: "Nur lesen",
  phantom: "Phantom",
  ledger: "Ledger",
};

const CAPS: Record<WalletMode, [boolean, boolean, boolean]> = {
  phantom: [true, true, false],
  ledger: [true, true, true],
  walletConnect: [true, true, false],
  apiWallet: [true, false, false],
  readOnly: [false, false, false],
};

export const METHODS: { id: WalletMode; icon: LucideIcon; tag: string; blurb: string }[] = [
  { id: "phantom", icon: Ghost, tag: "Am schnellsten", blurb: "Browser-Erweiterung, Freigabe mit einem Klick" },
  { id: "ledger", icon: Usb, tag: "Am sichersten", blurb: "Hardware-Wallet per USB, Auszahlungen am Gerät" },
  { id: "walletConnect", icon: Link2, tag: "Handy-Wallets", blurb: "MetaMask, Rabby und andere per QR-Code" },
  { id: "apiWallet", icon: KeyRound, tag: "Nur Handeln", blurb: "Key von der Hyperliquid-Website importieren" },
  { id: "readOnly", icon: Eye, tag: "Ohne Key", blurb: "Eine Adresse nur beobachten" },
];

export function Caps({ mode, inline = false }: { mode: WalletMode; inline?: boolean }) {
  const c = CAPS[mode];
  const items: [boolean, string, string][] = [
    [c[0], t("Handeln"), t("Orders setzen, ändern und stornieren, ohne Rückfrage")],
    [c[1], t("Auszahlen"), t("Auszahlen und Transfers, jedes Mal in der Wallet oder am Gerät bestätigt")],
    [c[2], t("Einzahlen"), t("Einzahlen direkt aus LTX")],
  ];
  return (
    <span className={`flex ${inline ? "flex-row flex-wrap gap-x-3 gap-y-1" : "flex-col gap-1"}`}>
      {items.map(([ok, label, title]) => (
        <span key={label} title={title} className={`flex items-center gap-1 text-label ${ok ? "text-secondary" : "text-muted"}`}>
          {ok ? <Check size={12} strokeWidth={2.25} className="text-long" /> : <X size={12} strokeWidth={2.25} className="opacity-60" />}
          {label}
        </span>
      ))}
    </span>
  );
}

export function useAccountRun() {
  const notify = useNotices((s) => s.push);
  const [busy, setBusy] = useState(false);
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
  return { busy, run, notify };
}

function TextField({ label, value, onChange, placeholder, className = "" }: { label?: string; value: string; onChange: (v: string) => void; placeholder?: string; className?: string }) {
  return (
    <label className={`flex flex-col gap-1 ${className}`}>
      {label && <span className="text-label text-muted">{label}</span>}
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

function Heading({ children }: { children: ReactNode }) {
  return <span className="text-label font-semibold uppercase tracking-wider text-muted">{children}</span>;
}

function Steps({ items }: { items: ReactNode[] }) {
  return (
    <ol className="flex flex-col gap-2">
      {items.map((it, i) => (
        <li key={i} className="flex gap-2.5 text-data leading-5 text-secondary">
          <span className="flex size-5 shrink-0 items-center justify-center rounded-full bg-accent/15 text-[11px] font-semibold text-accent tnum">{i + 1}</span>
          <span>{it}</span>
        </li>
      ))}
    </ol>
  );
}

function Bullets({ items, icon: Icon, tone }: { items: ReactNode[]; icon: LucideIcon; tone: string }) {
  return (
    <ul className="flex flex-col gap-1.5">
      {items.map((it, i) => (
        <li key={i} className="flex gap-2 text-data leading-5 text-secondary">
          <Icon size={14} strokeWidth={1.75} className={`mt-[3px] shrink-0 ${tone}`} />
          <span>{it}</span>
        </li>
      ))}
    </ul>
  );
}

function Guide({
  intro,
  needs,
  steps,
  notes,
  trouble,
  children,
}: {
  intro: ReactNode;
  needs?: ReactNode[];
  steps: ReactNode[];
  notes?: ReactNode[];
  trouble?: [string, ReactNode][];
  children: ReactNode;
}) {
  return (
    <div className="flex flex-col gap-5">
      <p className="text-data leading-5 text-secondary">{intro}</p>
      <div className={`grid gap-5 ${needs ? "grid-cols-[2fr_3fr]" : "grid-cols-1"}`}>
        {needs && (
          <div className="flex flex-col gap-2">
            <Heading>{t("Voraussetzungen")}</Heading>
            <Bullets items={needs} icon={CircleCheck} tone="text-muted" />
          </div>
        )}
        <div className="flex flex-col gap-2">
          <Heading>{t("Ablauf")}</Heading>
          <Steps items={steps} />
        </div>
      </div>
      <div className="flex flex-col gap-3 rounded-control border border-accent/30 bg-accent/[0.04] p-3">{children}</div>
      {notes && notes.length > 0 && (
        <div className="flex flex-col gap-2">
          <Heading>{t("Gut zu wissen")}</Heading>
          <Bullets items={notes} icon={Info} tone="text-info" />
        </div>
      )}
      {trouble && trouble.length > 0 && (
        <details className="group rounded-control border border-hairline">
          <summary className="flex cursor-pointer list-none items-center gap-2 px-3 py-2 text-data font-medium text-primary hover:bg-hover">
            <ChevronRight size={14} strokeWidth={2} className="text-muted transition-transform group-open:rotate-90" />
            {t("Probleme beim Verbinden?")}
          </summary>
          <dl className="flex flex-col gap-3 px-3 pb-3 pt-1">
            {trouble.map(([q, a]) => (
              <div key={q} className="flex flex-col gap-0.5">
                <dt className="text-data font-medium text-primary">{q}</dt>
                <dd className="text-data leading-5 text-secondary">{a}</dd>
              </div>
            ))}
          </dl>
        </details>
      )}
    </div>
  );
}

const NOT_ACCEPTED = (): [string, string] => [
  t("Hyperliquid lehnt die Freigabe ab"),
  t("Die Adresse hat noch nie auf Hyperliquid eingezahlt, oder du bist im anderen Netz. Testnet und Mainnet sind getrennt."),
];

function PhantomGuide() {
  const { busy, run } = useAccountRun();
  const [label, setLabel] = useState("");
  const [waiting, setWaiting] = useState(false);
  return (
    <Guide
      intro={t(
        "LTX öffnet eine lokale Seite in Chrome oder deinem Standardbrowser. Dort verbindest du die Phantom-Erweiterung und signierst einmal die Freigabe. Die Seite läuft nur auf deinem Mac.",
      )}
      needs={[
        t("Phantom-Erweiterung in Chrome oder deinem Standardbrowser"),
        t("Ein Phantom-Konto mit Ethereum-Adresse, reine Solana-Konten gehen nicht"),
        t("Mit dieser Adresse schon einmal auf Hyperliquid eingezahlt"),
      ]}
      steps={[
        t("Optional eine Bezeichnung eintragen und auf „Mit Phantom verbinden“ klicken."),
        t("Im Browser Phantom verbinden und das Konto mit der Ethereum-Adresse wählen."),
        t("Die Freigabe „Approve Agent“ in Phantom signieren."),
        t("Zurück in LTX ist das Konto verbunden und aktiv. Den Browser-Tab kannst du schließen."),
      ]}
      notes={[
        t("Auszahlungen und Transfers bestätigst du jedes Mal in Phantom über dieselbe lokale Seite."),
        t("Phantom unterstützt Arbitrum nicht. Einzahlungen über die Arbitrum-Bridge gehen damit nicht, Auszahlungen landen trotzdem auf Arbitrum."),
      ]}
      trouble={[
        [t("Es öffnet sich kein Browser"), t("Prüfe, ob Chrome oder ein anderer Standardbrowser eingerichtet ist, und versuche es erneut.")],
        [t("Phantom zeigt keine Ethereum-Adresse"), t("In den Phantom-Einstellungen Ethereum als Netzwerk aktivieren oder ein Konto mit Ethereum-Adresse wählen.")],
        NOT_ACCEPTED(),
        [t("LTX wartet und nichts passiert"), t("Abbrechen, den Browser-Tab schließen und neu verbinden.")],
      ]}
    >
      <div className="flex items-end gap-2">
        <TextField className="flex-1" label={t("Bezeichnung")} value={label} onChange={setLabel} placeholder={t("optional, z. B. Hauptkonto")} />
        {waiting ? (
          <Button
            variant="outline"
            onClick={() => {
              void ipc.phantomCancel();
              setWaiting(false);
            }}
          >
            {t("Warte auf Phantom… Abbrechen")}
          </Button>
        ) : (
          <Button
            variant="primary"
            disabled={busy}
            onClick={async () => {
              setWaiting(true);
              await run(async () => {
                const a = await ipc.phantomConnect(label);
                await ipc.activateAccount(a.id);
                setLabel("");
              }, t("Phantom verbunden"));
              setWaiting(false);
            }}
          >
            <Ghost size={14} strokeWidth={1.75} /> {t("Mit Phantom verbinden")}
          </Button>
        )}
      </div>
    </Guide>
  );
}

function LedgerGuide() {
  const { busy, run, notify } = useAccountRun();
  const [label, setLabel] = useState("");
  const [index, setIndex] = useState("0");
  const [waiting, setWaiting] = useState(false);
  const [amount, setAmount] = useState("");
  const [addr, setAddr] = useState<string | null>(null);
  return (
    <Guide
      intro={t(
        "LTX spricht den Ledger direkt per USB an, ohne Ledger Wallet und ohne WalletConnect. Du bestätigst einmal die Adresse und die Freigabe am Gerät. Danach handelt LTX ohne Rückfragen, Geld bewegt sich aber nur mit Bestätigung am Ledger.",
      )}
      needs={[
        t("Ledger mit aktueller Firmware und installierter Ethereum-App"),
        t("„Blind signing“ in der Ethereum-App eingeschaltet, weil Hyperliquid-Signaturen als Hash erscheinen"),
        t("Ledger Wallet (früher Ledger Live) geschlossen, sonst ist das Gerät belegt"),
        t("Verbindung per USB-Kabel, nicht per Bluetooth"),
      ]}
      steps={[
        t("Ledger anschließen, entsperren und die Ethereum-App öffnen."),
        t("Das Konto auf dem Ledger wählen. #1 ist das erste Konto, wie in Ledger Wallet."),
        t("Neue Adresse? Erst „Adresse anzeigen“, dann USDC und etwas ETH über Arbitrum One dorthin schicken und unten einzahlen."),
        t("„Ledger verbinden“ klicken und am Gerät zuerst die Adresse, dann die Freigabe bestätigen."),
      ]}
      notes={[
        t("Auszahlungen und Transfers bestätigst du jedes Mal am Ledger."),
        t("Zum Handeln muss der Ledger nicht angeschlossen bleiben. Er wird nur für Freigabe, Ein- und Auszahlungen gebraucht."),
      ]}
      trouble={[
        [t("Ledger wird nicht gefunden"), t("Gerät entsperren, Ethereum-App öffnen, Ledger Wallet schließen und ein anderes Kabel oder einen anderen USB-Port probieren.")],
        [t("Das Gerät bricht die Signatur ab"), t("In der Ethereum-App unter Einstellungen „Blind signing“ einschalten.")],
        [t("Es erscheint die falsche Adresse"), t("Ein anderes Konto (#1 bis #4) wählen und mit „Adresse anzeigen“ vergleichen.")],
        [t("Die Einzahlung schlägt fehl"), t("Auf Arbitrum fehlt ETH für die Netzwerkgebühr, oder der Betrag liegt unter 5 USDC.")],
        NOT_ACCEPTED(),
      ]}
    >
      <div className="flex flex-wrap items-end gap-2">
        <TextField className="min-w-40 flex-1" label={t("Bezeichnung")} value={label} onChange={setLabel} placeholder={t("optional, z. B. Hauptkonto")} />
        <div className="flex flex-col gap-1">
          <span className="text-label text-muted">{t("Konto auf dem Ledger")}</span>
          <Segmented
            className="w-56"
            value={index}
            onChange={(v) => {
              setIndex(v);
              setAddr(null);
            }}
            options={["0", "1", "2", "3"].map((i) => ({ id: i, label: `#${Number(i) + 1}` }))}
          />
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <Button
          variant="outline"
          disabled={busy || waiting}
          onClick={async () => {
            setWaiting(true);
            notify({ level: "info", title: "Ledger", body: t("Adresse wird am Ledger angezeigt. Bitte dort vergleichen und bestätigen.") });
            try {
              setAddr(await ipc.ledgerAddress(Number(index)));
            } catch (e) {
              notify({ level: "error", title: "Ledger", body: errorText(e) });
            } finally {
              setWaiting(false);
            }
          }}
        >
          <ScanEye size={14} strokeWidth={1.75} /> {t("Adresse anzeigen")}
        </Button>
        <Button
          variant="primary"
          disabled={busy || waiting}
          onClick={async () => {
            setWaiting(true);
            notify({ level: "info", title: "Ledger", body: t("Bitte am Ledger zuerst die Adresse, dann die Freigabe bestätigen.") });
            await run(async () => {
              const a = await ipc.ledgerConnect(label, Number(index));
              await ipc.activateAccount(a.id);
              setLabel("");
            }, t("Ledger verbunden"));
            setWaiting(false);
          }}
        >
          <Usb size={14} strokeWidth={1.75} /> {waiting ? t("Am Ledger bestätigen…") : t("Ledger verbinden")}
        </Button>
      </div>
      {addr && (
        <div className="flex flex-col gap-1.5">
          <div className="flex items-center gap-2">
            <code className="rounded-control bg-elevated px-2 py-1 text-label tnum text-primary">{addr}</code>
            <Button
              variant="ghost"
              title={t("Adresse kopieren")}
              onClick={() => void navigator.clipboard.writeText(addr).then(() => notify({ level: "success", title: "Ledger", body: t("Adresse kopiert") }))}
            >
              <Copy size={13} />
            </Button>
          </div>
          <span className="text-label text-muted">
            {t(
              "Diese Adresse ist dein Hyperliquid-Konto und zugleich deine Arbitrum-Adresse. Von deiner Börse oder Wallet USDC und etwas ETH mit dem Netz „Arbitrum One“ hierhin senden, dann unten einzahlen.",
            )}
          </span>
        </div>
      )}
      <div className="flex flex-col gap-2 border-t border-hairline pt-3">
        <span className="text-data font-medium text-primary">{t("Einzahlen vom Ledger")}</span>
        <span className="text-label leading-4 text-muted">
          {t(
            "Schickt USDC von deiner Ledger-Adresse auf Arbitrum an die Hyperliquid-Bridge; gutgeschrieben wird dieselbe Adresse, meist in unter einer Minute. Auf Arbitrum brauchst du USDC und etwas ETH für die Netzwerkgebühr (Bruchteile eines Cents). Unter 5 USDC geht verloren und wird deshalb abgelehnt.",
          )}
        </span>
        <div className="flex items-end gap-2">
          <NumberInput className="w-40" value={amount} onChange={setAmount} suffix="USDC" />
          <ConfirmButton
            variant="outline"
            disabled={busy || waiting || !(Number(amount) >= 5)}
            confirmLabel={t("{amount} USDC einzahlen?", { amount })}
            onConfirm={async () => {
              setWaiting(true);
              notify({ level: "info", title: t("Einzahlung"), body: t("Bitte am Ledger prüfen und bestätigen.") });
              try {
                const msg = await ipc.ledgerDeposit(Number(index), amount);
                notify({ level: "success", title: t("Einzahlung"), body: msg });
                setAmount("");
              } catch (e) {
                notify({ level: "error", title: t("Einzahlung"), body: errorText(e) });
              } finally {
                setWaiting(false);
              }
            }}
          >
            {t("Einzahlen")}
          </ConfirmButton>
        </div>
      </div>
    </Guide>
  );
}

function WalletConnectGuide() {
  const settings = useSettings((s) => s.s);
  const save = useSettings((s) => s.save);
  const saved = settings?.reownProjectId ?? "";
  const [projectId, setProjectId] = useState(saved);
  const [edit, setEdit] = useState(false);
  const [label, setLabel] = useState("");
  const [open, setOpen] = useState(false);
  const hasProject = Boolean(saved);
  return (
    <Guide
      intro={t(
        "Für Wallets auf dem Handy oder am Desktop, die WalletConnect können, etwa MetaMask, Rabby, Rainbow oder Trust Wallet. Du scannst einen QR-Code und signierst einmal die Freigabe.",
      )}
      needs={[
        t("Eine Wallet mit WalletConnect"),
        t("Eine kostenlose Reown-Project-ID, einmalig einzurichten"),
        t("Mit dieser Adresse schon einmal auf Hyperliquid eingezahlt"),
      ]}
      steps={[
        t("Einmalig die Reown-Project-ID eintragen und speichern."),
        t("Auf „Wallet verbinden“ klicken. Es erscheint ein QR-Code."),
        t("Den Code mit der Wallet scannen oder den Link kopieren und die Verbindung in der Wallet bestätigen."),
        t("Die Freigabe „Approve Agent“ in der Wallet signieren. Ab dann signiert LTX Orders ohne Rückfrage."),
      ]}
      notes={[
        t("Auszahlungen, Transfers und Staking bestätigst du jedes Mal in der Wallet."),
        t("Für Vault-Transfers muss die Wallet eine Signatur mit Chain-ID 1337 erlauben. Manche Wallets lehnen das ab."),
      ]}
      trouble={[
        [t("Es erscheint kein QR-Code"), t("Project-ID prüfen. Manche Netzwerke sperren das WalletConnect-Relay, dann hilft ein anderes Netz.")],
        [t("Die Wallet zeigt keine Anfrage"), t("Die Wallet-App öffnen und kurz warten, oder den Link kopieren und in der Wallet einfügen.")],
        NOT_ACCEPTED(),
      ]}
    >
      {!hasProject || edit ? (
        <div className="flex flex-col gap-2">
          <span className="text-data font-medium text-primary">{t("Reown-Project-ID einrichten")}</span>
          <ol className="flex list-decimal flex-col gap-0.5 pl-5 text-label text-secondary">
            <li>{t("Auf {site} kostenlos ein Konto anlegen.", { site: "dashboard.reown.com" })}</li>
            <li>{t("Ein neues Projekt erstellen und dessen Project-ID kopieren.")}</li>
            <li>{t("Hier einfügen und speichern.")}</li>
          </ol>
          <span className="text-label text-muted">{t("Die ID ist kein Geheimnis. Sie meldet LTX nur beim WalletConnect-Relay an.")}</span>
          <div className="flex items-end gap-2">
            <TextField className="flex-1" label={t("Reown-Project-ID")} value={projectId} onChange={setProjectId} placeholder={t("Aus dem Reown-Dashboard")} />
            <Button
              variant="outline"
              disabled={!projectId.trim()}
              onClick={async () => {
                await save({ reownProjectId: projectId.trim() || null });
                setEdit(false);
              }}
            >
              {t("Project-ID speichern")}
            </Button>
          </div>
        </div>
      ) : (
        <div className="flex items-center gap-2 text-label text-secondary">
          <Check size={13} strokeWidth={2.25} className="text-long" />
          {t("Project-ID gespeichert")}
          <code className="text-muted">{saved.slice(0, 6)}…</code>
          <button className="text-accent hover:underline" onClick={() => setEdit(true)}>
            {t("Ändern")}
          </button>
        </div>
      )}
      <div className="flex items-end gap-2">
        <TextField className="flex-1" label={t("Bezeichnung")} value={label} onChange={setLabel} placeholder={t("optional, z. B. Hauptkonto")} />
        <Button variant="primary" disabled={!hasProject} title={hasProject ? undefined : t("Erst eine Reown-Project-ID speichern")} onClick={() => setOpen(true)}>
          <Link2 size={14} strokeWidth={1.75} /> {t("Wallet verbinden")}
        </Button>
      </div>
      {open && hasProject && <WalletConnectDialog projectId={saved} label={label} onClose={() => setOpen(false)} />}
    </Guide>
  );
}

function ApiWalletGuide() {
  const { busy, run } = useAccountRun();
  const net = useConnection((s) => s.network);
  const [address, setAddress] = useState("");
  const [label, setLabel] = useState("");
  const site = net === "mainnet" ? "app.hyperliquid.xyz" : "app.hyperliquid-testnet.xyz";
  return (
    <Guide
      intro={t(
        "Für reines Handeln ohne Wallet-App. Du legst auf der Hyperliquid-Website eine API-Wallet an und importierst ihren Key. Sie kann Orders signieren, aber kein Geld bewegen. Ein- und Auszahlungen machst du weiter auf der Website.",
      )}
      needs={[t("Ein Hyperliquid-Konto mit Guthaben"), t("Die Adresse deines Hauptkontos")]}
      steps={[
        t("{site} öffnen und deine Wallet verbinden. LTX ist gerade im {net}, die API-Wallet muss im selben Netz liegen.", {
          site,
          net: net === "mainnet" ? "Mainnet" : "Testnet",
        }),
        t("Im Menü „API“ eine neue API-Wallet erzeugen, benennen und autorisieren."),
        t("Den Private Key der API-Wallet kopieren."),
        t("Hier die Adresse deines Hauptkontos eintragen und „Key aus Zwischenablage importieren“ klicken."),
      ]}
      notes={[
        t("LTX liest den Key direkt aus der Zwischenablage in die macOS-Keychain und leert die Zwischenablage danach. Der Key erscheint nie auf dem Bildschirm."),
        t("Nie den Key deiner Haupt-Wallet verwenden. LTX lehnt ihn ab."),
      ]}
      trouble={[
        [t("„Nicht freigegeben“"), t("Die API-Wallet wurde im anderen Netz angelegt, oder die Autorisierung auf der Website ist nicht abgeschlossen.")],
        [t("„Key des Hauptkontos“"), t("Du hast den Key deiner Wallet kopiert, nicht den der API-Wallet.")],
        [t("„Gehört zu einem anderen Hauptkonto“"), t("Die eingetragene Adresse passt nicht zur API-Wallet. Adresse des Hauptkontos prüfen.")],
      ]}
    >
      <div className="grid grid-cols-[3fr_2fr] gap-2">
        <TextField label={t("Adresse des Hauptkontos")} value={address} onChange={setAddress} placeholder="0x…" />
        <TextField label={t("Bezeichnung")} value={label} onChange={setLabel} placeholder={t("optional")} />
      </div>
      <div>
        <Button
          variant="primary"
          disabled={busy || !address.trim()}
          onClick={() =>
            run(async () => {
              const a = await ipc.importApiWallet(address.trim(), label);
              await ipc.activateAccount(a.id);
              setAddress("");
              setLabel("");
            }, t("API-Wallet importiert"))
          }
        >
          <KeyRound size={14} strokeWidth={1.75} /> {t("Key aus Zwischenablage importieren")}
        </Button>
      </div>
    </Guide>
  );
}

function ReadOnlyGuide() {
  const { busy, run } = useAccountRun();
  const [address, setAddress] = useState("");
  const [label, setLabel] = useState("");
  return (
    <Guide
      intro={t(
        "Beobachte eine beliebige Hyperliquid-Adresse mit Positionen, Orders, Portfolio und Historie. LTX braucht dafür keinen Key und kann mit diesem Konto nicht handeln.",
      )}
      steps={[t("Adresse eintragen, optional mit Bezeichnung."), t("Auf „Beobachten“ klicken. Das Konto ist sofort aktiv.")]}
      notes={[t("Praktisch für ein zweites Konto, einen Vault oder um einem Trader zu folgen.")]}
    >
      <div className="grid grid-cols-[3fr_2fr] gap-2">
        <TextField label={t("Adresse")} value={address} onChange={setAddress} placeholder="0x…" />
        <TextField label={t("Bezeichnung")} value={label} onChange={setLabel} placeholder={t("optional")} />
      </div>
      <div>
        <Button
          variant="outline"
          disabled={busy || !address.trim()}
          onClick={() =>
            run(async () => {
              const a = await ipc.addWatchAccount(address.trim(), label);
              await ipc.activateAccount(a.id);
              setAddress("");
              setLabel("");
            }, t("Adresse hinzugefügt"))
          }
        >
          <Eye size={14} strokeWidth={1.75} /> {t("Beobachten")}
        </Button>
      </div>
    </Guide>
  );
}

export function MethodGuide({ mode }: { mode: WalletMode }) {
  if (mode === "phantom") return <PhantomGuide />;
  if (mode === "ledger") return <LedgerGuide />;
  if (mode === "walletConnect") return <WalletConnectGuide />;
  if (mode === "apiWallet") return <ApiWalletGuide />;
  return <ReadOnlyGuide />;
}
