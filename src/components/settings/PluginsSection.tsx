import { useEffect, useState } from "react";
import { FolderPlus } from "lucide-react";
import type { PluginInfo, PluginInspect, PluginManifest, PluginPermission } from "../../bindings";
import { errorText, ipc } from "../../lib/ipc";
import { t } from "../../lib/i18n";
import { useNotices } from "../../stores/notices";
import { usePlugins } from "../../stores/plugins";
import { Button, ConfirmButton, Dialog } from "../ui";
import { SettingCard, SettingRow, Toggle } from "./kit";

const ok = (title: string, body: string) => useNotices.getState().push({ level: "success", title, body });
const fail = (title: string, e: unknown) => useNotices.getState().push({ level: "error", title, body: errorText(e) });

const PERMS: Record<PluginPermission, { name: string; text: string }> = {
  candles: { name: "Kerzen", text: "Kerzen des Charts mit Zeit, Eröffnung, Hoch, Tief, Schluss und Volumen" },
  ticker: { name: "Ticker", text: "Kontext des aktiven Markts: Mark, Mid, Funding, Open Interest, 24-h-Werte" },
  markets: { name: "Marktliste", text: "Alle Märkte mit ihren Kontexten" },
  book: { name: "Orderbuch", text: "Die besten 20 Stufen des aktiven Markts" },
};

const KIND = { indicator: "Indikator im Chart", panel: "Panel unten auf der Trade-Seite" } as const;

function bytes(n: number) {
  return n < 1024 ? `${n} B` : n < 1024 * 1024 ? `${(n / 1024).toFixed(0)} KB` : `${(n / 1024 / 1024).toFixed(1)} MB`;
}

function PermList({ perms }: { perms: PluginPermission[] }) {
  if (!perms.length) return <p className="text-data text-secondary">{t("Keine Daten. Das Plugin bekommt nur Markt und Farben.")}</p>;
  return (
    <ul className="flex flex-col gap-1.5">
      {perms.map((p) => (
        <li key={p} className="flex flex-col rounded-control border border-hairline bg-panel px-2.5 py-1.5">
          <span className="text-data font-medium text-primary">{t(PERMS[p].name)}</span>
          <span className="text-label text-muted">{t(PERMS[p].text)}</span>
        </li>
      ))}
    </ul>
  );
}

function ApproveDialog({
  manifest,
  extra,
  action,
  onConfirm,
  onClose,
}: {
  manifest: PluginManifest;
  extra?: string;
  action: string;
  onConfirm: () => Promise<void>;
  onClose: () => void;
}) {
  const [busy, setBusy] = useState(false);
  return (
    <Dialog title={`${manifest.name} ${manifest.version}`} onClose={onClose} width={440}>
      <p className="text-data text-secondary">
        {t("{kind}. Läuft abgeschottet ohne Netzwerk, ohne Schlüssel und ohne Order-Befehle. Es bekommt nur diese Daten:", { kind: t(KIND[manifest.type]) })}
      </p>
      <PermList perms={manifest.permissions} />
      {extra && <p className="text-label text-muted">{extra}</p>}
      <div className="flex justify-end gap-2">
        <Button variant="ghost" onClick={onClose}>
          {t("Abbrechen")}
        </Button>
        <Button
          variant="primary"
          disabled={busy}
          onClick={() => {
            setBusy(true);
            void onConfirm().finally(() => setBusy(false));
          }}
        >
          {action}
        </Button>
      </div>
    </Dialog>
  );
}

function PluginRow({ p, onApprove }: { p: PluginInfo; onApprove: (p: PluginInfo) => void }) {
  const set = usePlugins((s) => s.set);
  const m = p.manifest;
  const toggle = (on: boolean) => {
    if (on && p.needsApproval) return onApprove(p);
    void ipc.pluginSetEnabled(p.folder, on, false).then(set, (e) => fail("Plugin", e));
  };
  const desc = p.error ? (
    p.error
  ) : (
    <>
      {m ? `${m.version} · ${t(KIND[m.type])}` : ""}
      {m && ` · ${m.permissions.length ? m.permissions.map((x) => t(PERMS[x].name)).join(", ") : t("keine Daten")}`}
      {p.needsApproval && ` · ${t("Rechte geändert, beim Einschalten neu bestätigen")}`}
    </>
  );
  return (
    <SettingRow title={m?.name ?? p.folder} description={desc} warn={Boolean(p.error)}>
      <ConfirmButton
        confirmLabel={t("Löschen?")}
        onConfirm={() => void ipc.pluginRemove(p.folder).then((s) => (set(s), ok("Plugin", t("Gelöscht"))), (e) => fail("Plugin", e))}
      >
        {t("Löschen")}
      </ConfirmButton>
      <Toggle checked={p.enabled} disabled={Boolean(p.error)} onChange={toggle} label={m?.name ?? p.folder} />
    </SettingRow>
  );
}

export function PluginsSection() {
  const state = usePlugins((s) => s.state);
  const set = usePlugins((s) => s.set);
  const [inspect, setInspect] = useState<PluginInspect | null>(null);
  const [approve, setApprove] = useState<PluginInfo | null>(null);
  useEffect(() => {
    void usePlugins.getState().load().catch((e) => fail("Plugins", e));
  }, []);
  const pick = () =>
    void ipc.pluginInspect().then(
      (r) => r && setInspect(r),
      (e) => fail(t("Plugin prüfen"), e),
    );
  return (
    <>
      <SettingCard
        title={t("Installierte Plugins")}
        footer={
          <div className="flex items-center justify-between gap-4">
            <span className="min-w-0 truncate text-label text-muted" title={state?.dir}>
              {state?.dir}
            </span>
            <Button variant="primary" onClick={pick}>
              <FolderPlus size={13} /> {t("Plugin installieren")}
            </Button>
          </div>
        }
      >
        {state?.plugins.length ? (
          state.plugins.map((p) => <PluginRow key={p.folder} p={p} onApprove={setApprove} />)
        ) : (
          <SettingRow title={t("Noch keine Plugins")} description={t("Einen Plugin-Ordner mit manifest.json wählen, zum Beispiel aus plugins/examples im Repo.")} />
        )}
      </SettingCard>
      <SettingCard title={t("Regeln")}>
        <SettingRow title={t("Nur lesend")} description={t("Plugins sehen Marktdaten nach ihren Rechten. Konto, Schlüssel, Orders und LTX-Befehle bleiben gesperrt.")} />
        <SettingRow title={t("Ohne Netzwerk")} description={t("Eigener Ursprung in einer Sandbox, CSP ohne Verbindungen, Formulare und weitere Frames.")} />
        <SettingRow title={t("Standardmäßig aus")} description={t("Neue Plugins sind nach der Installation aus. Ändern sich die Rechte, fragt LTX beim Einschalten erneut.")} />
      </SettingCard>
      {inspect && (
        <ApproveDialog
          manifest={inspect.manifest}
          extra={
            inspect.replaces
              ? t("{files} Dateien, {size}. Ersetzt die installierte Version {version}. Nach der Installation ist das Plugin aus.", {
                  files: inspect.files,
                  size: bytes(inspect.bytes),
                  version: inspect.replaces,
                })
              : t("{files} Dateien, {size}. Nach der Installation ist das Plugin aus.", { files: inspect.files, size: bytes(inspect.bytes) })
          }
          action={t("Rechte bestätigen und installieren")}
          onClose={() => setInspect(null)}
          onConfirm={() =>
            ipc.pluginInstall(inspect.token, true).then(
              (s) => {
                set(s);
                setInspect(null);
                ok("Plugin", t("{name} installiert, zum Nutzen einschalten", { name: inspect.manifest.name }));
              },
              (e) => fail(t("Plugin installieren"), e),
            )
          }
        />
      )}
      {approve?.manifest && (
        <ApproveDialog
          manifest={approve.manifest}
          action={t("Rechte bestätigen und einschalten")}
          onClose={() => setApprove(null)}
          onConfirm={() =>
            ipc.pluginSetEnabled(approve.folder, true, true).then(
              (s) => {
                set(s);
                setApprove(null);
              },
              (e) => fail("Plugin", e),
            )
          }
        />
      )}
    </>
  );
}

