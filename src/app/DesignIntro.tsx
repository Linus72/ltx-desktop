import { useEffect, useState } from "react";
import { Sparkles } from "lucide-react";
import { THEMES, themeById } from "../lib/themes";
import { ipc } from "../lib/ipc";
import { t } from "../lib/i18n";
import { useSettings } from "../stores/settings";
import { Button, Dialog } from "../components/ui";
import { ThemeCard } from "../components/settings/ThemePicker";

export const DESIGN_INTRO_KEY = "design-intro-v1";

export function markDesignIntroSeen() {
  return ipc.setKv(DESIGN_INTRO_KEY, true).catch(() => {});
}

export function DesignIntro() {
  const s = useSettings((x) => x.s);
  const save = useSettings((x) => x.save);
  const ready = s?.onboarded === true && s.riskNoticeAccepted === true;
  const [previous, setPrevious] = useState<string | null>(null);

  useEffect(() => {
    if (!ready) return;
    let alive = true;
    ipc
      .getKv<boolean>(DESIGN_INTRO_KEY)
      .then((seen) => {
        if (alive && !seen) setPrevious(useSettings.getState().s?.theme ?? "glas");
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [ready]);

  if (!s || previous == null) return null;

  const close = (keep: boolean) => {
    if (!keep && previous !== s.theme) void save({ theme: previous });
    void markDesignIntroSeen();
    setPrevious(null);
  };
  const prev = themeById(previous);
  const choices = THEMES.filter((th) => th.isNew || th.id === prev.id);

  return (
    <Dialog title={t("Neue Designs")} onClose={() => close(false)} width={1000}>
      <div className="flex items-start gap-3">
        <span className="flex size-9 shrink-0 items-center justify-center rounded-control bg-hover text-accent">
          <Sparkles size={18} strokeWidth={1.75} />
        </span>
        <p className="text-input leading-6 text-secondary">
          {t(
            "Vier neue Designs sind da: Glas und Glas Hell mit schwebenden Liquid-Glass-Flächen und SF Pro, Broker im ruhigen Schwarz-Weiß-Look einer Neobroker-App und Bernstein als kantiges Terminal in SF Mono. Ein Klick wendet das Design sofort an.",
          )}
        </p>
      </div>
      <div className="grid gap-3" style={{ gridTemplateColumns: `repeat(${choices.length}, minmax(0, 1fr))` }}>
        {choices.map((th) => (
          <ThemeCard
            key={th.id}
            th={th}
            on={s.theme === th.id}
            upRed={s.upRed}
            tag={th.id === prev.id && !th.isNew ? t("Bisher") : undefined}
            onPick={() => void save({ theme: th.id })}
          />
        ))}
      </div>
      <div className="flex items-center justify-between pt-1">
        <span className="text-label text-muted">{t("Alle Designs findest du später oben rechts und in den Einstellungen.")}</span>
        <div className="flex gap-2">
          <Button variant="ghost" onClick={() => close(false)}>
            {t("Beim bisherigen bleiben")}
          </Button>
          <Button variant="primary" onClick={() => close(true)} autoFocus>
            {t("Übernehmen")}
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
