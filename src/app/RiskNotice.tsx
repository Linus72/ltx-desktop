import { useState } from "react";
import { TriangleAlert } from "lucide-react";
import { t } from "../lib/i18n";
import { useSettings } from "../stores/settings";
import { Button, Checkbox } from "../components/ui";
import { LogoMark } from "../components/Logo";

export function RiskNotice() {
  const save = useSettings((s) => s.save);
  const [ok, setOk] = useState(false);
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
  const accept = async () => {
    setBusy(true);
    setFailed(false);
    try {
      await save({ riskNoticeAccepted: true });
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
          <div className="flex flex-col gap-0.5">
            <div className="flex items-center gap-2">
              <h1 id="risk-notice-title" className="text-[20px] font-semibold leading-7 tracking-tight text-primary">
                {t("Bevor du startest")}
              </h1>
              <span className="rounded-control bg-warning/15 px-1.5 py-0.5 text-label font-semibold text-warning">Beta</span>
            </div>
            <span className="text-label text-muted">{t("Bitte lies diesen Hinweis einmal vollständig.")}</span>
          </div>
        </div>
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
        {failed && <p className="text-label text-short">{t("Konnte nicht gespeichert werden. Bitte versuche es erneut.")}</p>}
        <Button variant="primary" disabled={!ok || busy} onClick={() => void accept()}>
          {t("Verstanden, weiter")}
        </Button>
      </div>
    </div>
  );
}
