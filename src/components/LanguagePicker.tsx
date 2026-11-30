import { Languages } from "lucide-react";
import { t } from "../lib/i18n";
import { useSettings } from "../stores/settings";
import { Segmented } from "./ui";

export function LanguagePicker({ className = "w-72" }: { className?: string }) {
  const s = useSettings((x) => x.s);
  const save = useSettings((x) => x.save);
  if (!s) return null;
  const value = s.language === "de" || s.language === "en" ? s.language : "auto";
  return (
    <div className="flex items-center gap-2">
      <Languages size={15} strokeWidth={1.75} className="text-muted" />
      <Segmented
        className={className}
        value={value}
        onChange={(v) => void save({ language: v })}
        options={[
          { id: "auto", label: t("Automatisch") },
          { id: "de", label: "Deutsch" },
          { id: "en", label: "English" },
        ]}
      />
    </div>
  );
}
