import { useEffect, useRef, useState } from "react";
import { Columns3, LayoutDashboard, PanelLeft, PanelRight, Rows3, SquareStack } from "lucide-react";
import { PRESETS, useLayout, type BookMode } from "../../stores/layout";
import { useSettings } from "../../stores/settings";
import { t } from "../../lib/i18n";
import { Checkbox, Segmented } from "../ui";

function Mini({ id }: { id: string }) {
  const p = PRESETS.find((x) => x.id === id)!.l;
  const box = "rounded-[2px] bg-strong";
  const order = <div className={`${box} w-3`} style={{ background: "var(--color-accent)", opacity: 0.7 }} />;
  return (
    <div className="flex h-10 w-16 gap-[2px] rounded-control border border-hairline bg-base p-[3px]">
      {p.panelSide === "left" && order}
      <div className="flex flex-1 flex-col gap-[2px]">
        <div className="flex flex-1 gap-[2px]">
          <div className={`${box} flex-1`} />
          {p.showBook &&
            (p.bookMode === "split" ? (
              <>
                <div className={`${box} w-3`} />
                {p.showTrades && <div className={`${box} w-2`} />}
              </>
            ) : (
              <div className="flex w-3 flex-col gap-[2px]">
                <div className={`${box} flex-[3]`} />
                {p.showTrades && p.bookMode === "stack" && <div className={`${box} flex-[2]`} />}
              </div>
            ))}
        </div>
        {p.showBottom && <div className={`${box} h-2`} />}
      </div>
      {p.panelSide === "right" && order}
    </div>
  );
}

export function LayoutMenu() {
  const [open, setOpen] = useState(false);
  const l = useLayout();
  const s = useSettings((x) => x.s);
  const save = useSettings((x) => x.save);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => !box.current?.contains(e.target as Node) && setOpen(false);
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, [open]);
  return (
    <div ref={box} className="relative" data-tour="layout">
      <button
        onClick={() => setOpen((o) => !o)}
        aria-label={t("Layout anpassen")}
        title={t("Layout anpassen")}
        className={`flex h-7 items-center gap-1.5 rounded-control px-2 text-label hover:bg-hover ${open ? "bg-hover text-primary" : "text-secondary hover:text-primary"}`}
      >
        <LayoutDashboard size={16} strokeWidth={1.75} /> Layout
      </button>
      {open && (
        <div className="absolute right-0 top-9 z-50 flex w-[380px] flex-col gap-3 rounded-panel border border-strong bg-elevated p-3 fade-in">
          <span className="text-label text-muted">{t("Vorlagen")}</span>
          <div className="grid grid-cols-3 gap-2">
            {PRESETS.map((p) => (
              <button
                key={p.id}
                onClick={() => l.applyPreset(p.id)}
                title={t(p.hint)}
                className={`flex flex-col items-center gap-1 rounded-control border p-2 text-label ${
                  l.preset === p.id ? "border-accent text-primary" : "border-hairline text-secondary hover:border-strong hover:text-primary"
                }`}
              >
                <Mini id={p.id} />
                {t(p.name)}
              </button>
            ))}
          </div>
          <span className="text-label text-muted">{t("Order-Panel")}</span>
          <Segmented
            value={l.panelSide}
            onChange={(v) => l.set({ panelSide: v })}
            options={[
              { id: "left", label: t("Links") },
              { id: "right", label: t("Rechts") },
            ]}
          />
          <span className="flex items-center gap-1 text-label text-muted">
            {t("Orderbuch und Trades")} <PanelLeft size={12} /> <PanelRight size={12} />
          </span>
          <Segmented<BookMode>
            value={l.bookMode}
            onChange={(v) => l.set({ bookMode: v })}
            options={[
              { id: "stack", label: t("Gestapelt") },
              { id: "tabs", label: "Tabs" },
              { id: "split", label: t("Nebeneinander") },
            ]}
          />
          <span className="text-label text-muted">{t("Module")}</span>
          <div className="grid grid-cols-2 gap-2">
            <Checkbox checked={l.showBook} onChange={(v) => l.set({ showBook: v })} label={<span className="flex items-center gap-1"><Rows3 size={12} /> {t("Orderbuch")}</span>} />
            <Checkbox checked={l.showTrades} onChange={(v) => l.set({ showTrades: v })} label={<span className="flex items-center gap-1"><Columns3 size={12} /> Trades</span>} />
            <Checkbox checked={l.showAccount} onChange={(v) => l.set({ showAccount: v })} label={<span className="flex items-center gap-1"><SquareStack size={12} /> {t("Konto")}</span>} />
            <Checkbox checked={l.showBottom} onChange={(v) => l.set({ showBottom: v })} label={t("Positionen")} />
            <Checkbox checked={s?.showTicker ?? true} onChange={(v) => void save({ showTicker: v })} label={t("Favoriten-Leiste")} />
          </div>
          <span className="text-label text-muted">{t("Dichte")}</span>
          <Segmented
            value={s?.density ?? "kompakt"}
            onChange={(v) => void save({ density: v })}
            options={[
              { id: "kompakt", label: t("Kompakt") },
              { id: "komfort", label: t("Komfortabel") },
            ]}
          />
        </div>
      )}
    </div>
  );
}
