import { useState } from "react";
import type { Hotkey } from "../../bindings";
import { ACTION_LABELS, comboOf } from "../../app/hotkeys";
import { t } from "../../lib/i18n";
import { useSettings } from "../../stores/settings";
import { Button, Checkbox } from "../ui";

export function HotkeysSection() {
  const s = useSettings((x) => x.s);
  const save = useSettings((x) => x.save);
  const [recording, setRecording] = useState<string | null>(null);
  if (!s) return null;
  const update = (action: string, patch: Partial<Hotkey>) =>
    void save({ hotkeys: s.hotkeys.map((h) => (h.action === action ? { ...h, ...patch } : h)) });
  return (
    <div className="flex flex-col gap-3">
      <p className="text-data text-secondary">
        {t("Feld anklicken und die neue Kombination drücken. Order-Hotkeys sind standardmäßig aus und senden ohne Bestätigung, aber immer durch die Risiko-Prüfung.")}
      </p>
      {s.hotkeys.map((h) => (
        <div key={h.action} className="flex min-h-11 items-center gap-3 rounded-control border border-hairline bg-panel px-3 text-data">
          <span className={`flex-1 ${h.action.startsWith("order.") ? "text-warning" : "text-primary"}`}>
            {t(ACTION_LABELS[h.action] ?? h.action)}
          </span>
          <button
            onClick={() => setRecording(h.action)}
            onKeyDown={(e) => {
              if (recording !== h.action) return;
              e.preventDefault();
              e.stopPropagation();
              if (e.key === "Escape") return setRecording(null);
              const c = comboOf(e.nativeEvent);
              if (c) {
                update(h.action, { combo: c });
                setRecording(null);
              }
            }}
            onBlur={() => setRecording(null)}
            className={`h-input w-44 rounded-control border px-2 text-left tnum ${
              recording === h.action ? "border-accent text-accent" : "border-hairline bg-elevated text-secondary"
            }`}
          >
            {recording === h.action ? t("Taste drücken…") : h.combo.replace("Mod", "⌘")}
          </button>
          <Checkbox checked={h.enabled} onChange={(v) => update(h.action, { enabled: v })} label={t("aktiv")} />
        </div>
      ))}
      <Button
        variant="ghost"
        className="self-start"
        onClick={() => void save({ hotkeys: s.hotkeys.map((h) => ({ ...h, enabled: !h.action.startsWith("order.") })) })}
      >
        {t("Order-Hotkeys deaktivieren")}
      </Button>
    </div>
  );
}
