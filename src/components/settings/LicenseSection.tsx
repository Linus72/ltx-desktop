import { useState } from "react";
import type { LicenseStatus } from "../../bindings";
import { errorText, ipc } from "../../lib/ipc";
import { locale, t } from "../../lib/i18n";
import { useLicense } from "../../stores/license";
import { useNotices } from "../../stores/notices";
import { Button } from "../ui";
import { SettingCard, SettingRow } from "./kit";

const FEATURES = [
  "Stealth-Stops, Notfall-Stop und Materialisieren",
  "Automationen, Trailing und Bracket-Ziele",
  "Screener mit Filtern und Alarmen",
  "Lokales TWAP, Iceberg, Pair- und Carry-Ticket",
  "Termine, Nachrichtensperre, Handelszeiten und Outcomes",
  "Auswertung, Portfolio-Risiko und Steuer-Export",
  "Telegram-Fernbedienung",
  "Plugins",
];

const date = (ms: number) => new Date(ms).toLocaleDateString(locale(), { day: "2-digit", month: "2-digit", year: "numeric" });

function stateText(s: LicenseStatus): { text: string; warn: boolean } {
  switch (s.state) {
    case "valid":
      return { text: s.expires ? t("Aktiv bis {date}", { date: date(s.expires) }) : t("Aktiv, unbefristet"), warn: false };
    case "expired":
      return { text: s.expires ? t("Abgelaufen am {date}", { date: date(s.expires) }) : t("Abgelaufen"), warn: true };
    case "invalid":
      return { text: s.error ?? t("Gespeicherte Lizenz ist ungültig"), warn: true };
    default:
      return { text: t("Keine Lizenz eingesetzt"), warn: false };
  }
}

export function LicenseSection() {
  const status = useLicense((x) => x.status);
  const set = useLicense((x) => x.set);
  const [busy, setBusy] = useState(false);
  const push = useNotices.getState().push;
  const run = (fn: () => Promise<LicenseStatus>, done: string) => {
    setBusy(true);
    void fn()
      .then(
        (s) => {
          set(s);
          push({ level: "success", title: t("Lizenz"), body: done });
        },
        (e) => push({ level: "error", title: t("Lizenz"), body: errorText(e) }),
      )
      .finally(() => setBusy(false));
  };
  const st = status ? stateText(status) : null;
  const has = status != null && status.state !== "none";
  return (
    <>
      <SettingCard title="LTX Pro">
        <SettingRow title="Status" description={st?.text} warn={st?.warn}>
          {status?.name && <span className="text-data text-secondary">{status.name}</span>}
        </SettingRow>
        {status?.id && (
          <SettingRow title={t("Lizenz-ID")}>
            <span className="text-data tnum text-secondary">{status.id}</span>
          </SettingRow>
        )}
        <SettingRow
          title={t("Lizenz einsetzen")}
          description={t("Lizenzschlüssel kopieren und hier aus der Zwischenablage übernehmen. Die App prüft die Signatur offline und legt den Schlüssel im macOS-Schlüsselbund ab.")}
        >
          <Button variant="primary" disabled={busy} onClick={() => run(ipc.licenseInstall, t("Lizenz eingesetzt"))}>
            {t("Aus Zwischenablage")}
          </Button>
        </SettingRow>
        {has && (
          <SettingRow title={t("Lizenz entfernen")} description={t("Pro-Funktionen werden gesperrt, Stealth-Stops kommen an die Börse, Algo-Aufträge werden pausiert.")}>
            <Button variant="ghost" disabled={busy} onClick={() => run(ipc.licenseRemove, t("Lizenz entfernt"))}>
              {t("Entfernen")}
            </Button>
          </SettingRow>
        )}
      </SettingCard>
      <SettingCard
        title={t("Was Pro freischaltet")}
        footer={
          <span className="text-label leading-4 text-muted">
            {t("Touch ID, App-Sperre und das Materialisieren von Stops bleiben immer frei. Läuft eine Lizenz ab, legt LTX Stealth-Stops an die Börse und pausiert laufende Algo-Aufträge.")}
          </span>
        }
      >
        {FEATURES.map((f) => (
          <SettingRow key={f} title={t(f)} />
        ))}
      </SettingCard>
    </>
  );
}
