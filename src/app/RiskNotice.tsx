import { useState, type ReactNode } from "react";
import { Globe, RefreshCw, ShieldCheck, TriangleAlert } from "lucide-react";
import { t } from "../lib/i18n";
import { useSettings } from "../stores/settings";
import { Button, Checkbox } from "../components/ui";
import { Toggle } from "../components/settings/kit";
import { LogoMark } from "../components/Logo";

function Choice({
  icon,
  title,
  host,
  text,
  checked,
  onChange,
}: {
  icon: ReactNode;
  title: string;
  host: string;
  text: string;
  checked: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <div className="flex items-start gap-3 rounded-control border border-hairline bg-elevated p-3">
      <span className="mt-0.5 shrink-0 text-secondary">{icon}</span>
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <div className="flex flex-wrap items-baseline gap-x-2">
          <span className="text-data font-medium text-primary">{title}</span>
          <span className="tnum text-label text-muted">{host}</span>
        </div>
        <span className="text-label leading-4 text-muted">{text}</span>
      </div>
      <Toggle checked={checked} onChange={onChange} label={title} />
    </div>
  );
}

export function RiskNotice() {
  const s = useSettings((x) => x.s);
  const save = useSettings((x) => x.save);
  const [step, setStep] = useState<1 | 2>(1);
  const [ok, setOk] = useState(false);
  const [updates, setUpdates] = useState(s?.autoUpdate ?? true);
  const [doh, setDoh] = useState(s?.dnsOverHttps ?? false);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const points = [
    t("LTX ist Beta-Software. Sie kann Fehler enthalten, auch beim Senden von Orders, bei TP/SL und bei den Risiko-Regeln."),
    t("Der Handel mit Perpetuals und Hebel ist sehr riskant. Du kannst dein eingesetztes Geld vollständig verlieren, und das kann sehr schnell gehen."),
    t("LTX ist keine Anlageberatung. Jede Order ist deine eigene Entscheidung und geschieht auf dein eigenes Risiko."),
    t("LTX wird ohne jede Gewährleistung bereitgestellt (Apache-Lizenz 2.0). Für Verluste, Fehler oder Ausfälle wird keine Haftung übernommen."),
    t("LTX gehört nicht zu Hyperliquid. Deine Schlüssel bleiben auf deinem Mac oder deiner Hardware-Wallet, und niemand kann sie für dich wiederherstellen."),
    t("Starte im Testnet. Handle auf dem Mainnet nur mit Beträgen, deren Verlust du verkraften kannst."),
  ];
  const finish = async () => {
    setBusy(true);
    setFailed(false);
    try {
      await save({ autoUpdate: updates, dnsOverHttps: doh, riskNoticeAccepted: true });
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="fixed inset-0 z-[400] flex items-center justify-center bg-base p-6" role="dialog" aria-modal="true" aria-labelledby="risk-notice-title">
      <div data-tauri-drag-region className="absolute inset-x-0 top-0 h-10" />
      <div className="flex max-h-full w-full max-w-[560px] flex-col gap-4 overflow-y-auto rounded-panel border border-strong bg-panel p-6 shadow-lg">
        <div className="flex items-center gap-3">
          <LogoMark size={32} />
          <div className="flex min-w-0 flex-1 flex-col gap-0.5">
            <div className="flex items-center gap-2">
              <h1 id="risk-notice-title" className="text-[20px] font-semibold leading-7 tracking-tight text-primary">
                {step === 1 ? t("Bevor du startest") : t("Verbindungen")}
              </h1>
              <span className="rounded-control bg-warning/15 px-1.5 py-0.5 text-label font-semibold text-warning">Beta</span>
            </div>
            <span className="text-label text-muted">
              {step === 1 ? t("Bitte lies diesen Hinweis einmal vollständig.") : t("Du entscheidest, mit wem LTX außer Hyperliquid sprechen darf.")}
            </span>
          </div>
          <span className="tnum shrink-0 text-label text-muted">{step} / 2</span>
        </div>
        {step === 1 ? (
          <>
            <ul className="flex flex-col gap-2.5">
              {points.map((p) => (
                <li key={p} className="flex gap-2.5 text-data leading-5 text-secondary">
                  <TriangleAlert size={14} strokeWidth={1.75} className="mt-0.5 shrink-0 text-warning" />
                  <span>{p}</span>
                </li>
              ))}
            </ul>
            <div className="rounded-control border border-hairline bg-elevated p-3">
              <Checkbox
                checked={ok}
                onChange={setOk}
                label={<span className="text-data text-primary">{t("Ich habe den Hinweis gelesen und nutze LTX auf eigenes Risiko.")}</span>}
              />
            </div>
            <Button variant="primary" disabled={!ok} onClick={() => setStep(2)}>
              {t("Verstanden, weiter")}
            </Button>
          </>
        ) : (
          <>
            <div className="flex items-start gap-2.5 text-data leading-5 text-secondary">
              <ShieldCheck size={14} strokeWidth={1.75} className="mt-0.5 shrink-0 text-long" />
              <span>
                {t("LTX hat keinen eigenen Server und sendet keine Nutzungsdaten. Für Kurse und Orders spricht die App direkt mit Hyperliquid. Alles andere ist hier aufgeführt und lässt sich abschalten.")}
              </span>
            </div>
            <div className="flex flex-col gap-2">
              <Choice
                icon={<RefreshCw size={15} strokeWidth={1.75} />}
                title={t("Automatische Updates")}
                host="github.com"
                text={t("Fragt kurz nach dem Start und alle sechs Stunden bei GitHub nach einer neuen Version und prüft deren Signatur. Aus: Du prüfst selbst unter Einstellungen → Über LTX.")}
                checked={updates}
                onChange={setUpdates}
              />
              <Choice
                icon={<Globe size={15} strokeWidth={1.75} />}
                title={t("DNS über HTTPS")}
                host="1.1.1.1 · Cloudflare"
                text={t("Nur als Rückfall, wenn dein Netzwerk Hyperliquid über DNS sperrt. Cloudflare sieht dann, welche Adresse nachgeschlagen wird.")}
                checked={doh}
                onChange={setDoh}
              />
            </div>
            <p className="text-label leading-4 text-muted">
              {t("WalletConnect und die Arbitrum-Knoten für Ledger-Einzahlungen werden nur benutzt, wenn du diese Funktionen selbst startest. Alles lässt sich später in den Einstellungen ändern.")}
            </p>
            {failed && <p className="text-label text-short">{t("Konnte nicht gespeichert werden. Bitte versuche es erneut.")}</p>}
            <div className="flex gap-2">
              <Button disabled={busy} onClick={() => setStep(1)}>
                {t("Zurück")}
              </Button>
              <Button variant="primary" className="flex-1" disabled={busy} onClick={() => void finish()}>
                {t("LTX starten")}
              </Button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
