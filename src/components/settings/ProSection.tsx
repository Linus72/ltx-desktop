import { useState } from "react";
import type { ProSettings } from "../../bindings";
import { useSettings } from "../../stores/settings";
import { useNotices } from "../../stores/notices";
import { Button, NumberInput, Segmented } from "../ui";
import { SettingCard, SettingRow, Toggle } from "./kit";

export function ProSection() {
  const s = useSettings((x) => x.s);
  const save = useSettings((x) => x.save);
  const pro = s?.pro;
  const [slip, setSlip] = useState(pro?.stealthSlippagePct ?? "1");
  const [factor, setFactor] = useState(pro?.emergencyFactor ?? "2");
  const [gap, setGap] = useState(pro?.emergencyLiqGapPct ?? "1");
  const [maxR, setMaxR] = useState(pro?.emergencyMaxR ?? "2.5");
  const [after, setAfter] = useState(String(pro?.materializeAfterSecs ?? 30));
  if (!s || !pro) return null;
  const put = (patch: Partial<ProSettings>) => save({ pro: { ...pro, ...patch } });
  const dirty =
    slip !== pro.stealthSlippagePct ||
    factor !== pro.emergencyFactor ||
    gap !== pro.emergencyLiqGapPct ||
    maxR !== pro.emergencyMaxR ||
    after !== String(pro.materializeAfterSecs);
  return (
    <>
      <SettingCard title="Stop-Modus">
        <SettingRow
          title="Standard für neue Orders"
          description="Börse: Stop liegt sichtbar im Buch. Stealth: Stop bleibt lokal, an der Börse liegt nur ein weiter Notfall-Stop."
        >
          <Segmented
            value={pro.stopMode}
            onChange={(v) => void put({ stopMode: v })}
            options={[
              { id: "exchange", label: "Börse" },
              { id: "stealth", label: "Stealth" },
            ]}
          />
        </SettingRow>
        <SettingRow title="Preisquelle für Stealth-Stops" description="Mark entspricht den Stops der Börse. Mid und Last reagieren schneller, sind aber anfälliger für Dochte.">
          <Segmented
            value={pro.triggerSource}
            onChange={(v) => void put({ triggerSource: v })}
            options={[
              { id: "mark", label: "Mark" },
              { id: "mid", label: "Mid" },
              { id: "last", label: "Last" },
            ]}
          />
        </SettingRow>
      </SettingCard>
      <SettingCard
        title="Notfall-Stop und Ausführung"
        footer={
          <div className="flex items-center justify-between">
            <span className="text-label text-muted">Gilt für neue Pläne. Laufende Pläne behalten ihre Werte.</span>
            <Button
              variant="primary"
              disabled={!dirty}
              onClick={() =>
                void put({
                  stealthSlippagePct: slip || "1",
                  emergencyFactor: factor || "2",
                  emergencyLiqGapPct: gap || "1",
                  emergencyMaxR: maxR || "2.5",
                  materializeAfterSecs: Math.max(5, Number(after) || 30),
                }).then(() => useNotices.getState().push({ level: "success", title: "Stealth-Stops", body: "Gespeichert" }))
              }
            >
              Speichern
            </Button>
          </div>
        }
      >
        <SettingRow title="Slippage-Grenze beim Auslösen" description="Reduce-only IOC mit dieser Grenze zum Referenzpreis.">
          <NumberInput className="w-36" value={slip} onChange={setSlip} suffix="%" />
        </SettingRow>
        <SettingRow title="Abstand Notfall-Stop" description="Vielfaches des Abstands Einstieg zu lokalem Stop.">
          <NumberInput className="w-36" value={factor} onChange={setFactor} suffix="x" />
        </SettingRow>
        <SettingRow title="Mindestabstand zur Liquidation" description="In Prozent des Einstiegs. Liegt der Notfall-Stop näher, wird nicht signiert.">
          <NumberInput className="w-36" value={gap} onChange={setGap} suffix="%" />
        </SettingRow>
        <SettingRow title="Höchstverlust am Notfall-Stop" description="In R. Darüber blockt die Risiko-Prüfung.">
          <NumberInput className="w-36" value={maxR} onChange={setMaxR} suffix="R" />
        </SettingRow>
        <SettingRow title="Materialisieren nach Ausfall" description="Nach so vielen Sekunden ohne WebSocket gehen Stealth-Stops als echte Stops an die Börse.">
          <NumberInput className="w-36" value={after} onChange={setAfter} suffix="s" />
        </SettingRow>
      </SettingCard>
      <SettingCard title="Ausfallsicherheit">
        <SettingRow
          title="Mac wach halten"
          description="Solange Positionen oder Pläne offen sind. Ein zugeklapptes MacBook schläft in der Regel trotzdem, dann schützt der Notfall-Stop an der Börse."
        >
          <Toggle checked={pro.keepAwake} onChange={(v) => void put({ keepAwake: v })} label="Mac wach halten" />
        </SettingRow>
        <SettingRow title="Alarm bei Verbindungsabbruch" description="Ton und Mitteilung, wenn bei offener Position die Verbindung länger als 5 s fehlt.">
          <Toggle checked={pro.disconnectAlarm} onChange={(v) => void put({ disconnectAlarm: v })} label="Alarm bei Verbindungsabbruch" />
        </SettingRow>
      </SettingCard>
    </>
  );
}
