import { useState } from "react";
import type { LicenseStatus } from "../../bindings";
import { errorText, ipc } from "../../lib/ipc";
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

const date = (ms: number) => new Date(ms).toLocaleDateString("de-DE", { day: "2-digit", month: "2-digit", year: "numeric" });

function stateText(s: LicenseStatus): { text: string; warn: boolean } {
  switch (s.state) {
    case "valid":
      return { text: s.expires ? `Aktiv bis ${date(s.expires)}` : "Aktiv, unbefristet", warn: false };
    case "expired":
      return { text: s.expires ? `Abgelaufen am ${date(s.expires)}` : "Abgelaufen", warn: true };
    case "invalid":
      return { text: s.error ?? "Gespeicherte Lizenz ist ungültig", warn: true };
    default:
      return { text: "Keine Lizenz eingesetzt", warn: false };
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
          push({ level: "success", title: "Lizenz", body: done });
        },
        (e) => push({ level: "error", title: "Lizenz", body: errorText(e) }),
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
          <SettingRow title="Lizenz-ID">
            <span className="text-data tnum text-secondary">{status.id}</span>
          </SettingRow>
        )}
        <SettingRow
          title="Lizenz einsetzen"
          description="Lizenzschlüssel kopieren und hier aus der Zwischenablage übernehmen. Die App prüft die Signatur offline und legt den Schlüssel im macOS-Schlüsselbund ab."
        >
          <Button variant="primary" disabled={busy} onClick={() => run(ipc.licenseInstall, "Lizenz eingesetzt")}>
            Aus Zwischenablage
          </Button>
        </SettingRow>
        {has && (
          <SettingRow title="Lizenz entfernen" description="Pro-Funktionen werden gesperrt, Stealth-Stops kommen an die Börse, Algo-Aufträge werden pausiert.">
            <Button variant="ghost" disabled={busy} onClick={() => run(ipc.licenseRemove, "Lizenz entfernt")}>
              Entfernen
            </Button>
          </SettingRow>
        )}
      </SettingCard>
      <SettingCard
        title="Was Pro freischaltet"
        footer={
          <span className="text-label leading-4 text-muted">
            Touch ID, App-Sperre und das Materialisieren von Stops bleiben immer frei. Läuft eine Lizenz ab, legt LTX Stealth-Stops an die Börse und pausiert laufende Algo-Aufträge.
          </span>
        }
      >
        {FEATURES.map((f) => (
          <SettingRow key={f} title={f} />
        ))}
      </SettingCard>
    </>
  );
}
