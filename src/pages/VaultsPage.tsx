import { useEffect, useState } from "react";
import { RefreshCw } from "lucide-react";
import type { VaultInfo } from "../bindings";
import { errorText, ipc } from "../lib/ipc";
import { fmtCompact, fmtNum, fmtPct, shortAddr, signClass } from "../lib/format";
import { runUserAction, userSignBlocker } from "../lib/walletActions";
import { useAccount } from "../stores/account";
import { Button, Empty, NumberInput, Row } from "../components/ui";
import { t } from "../lib/i18n";

const EXTRA_KEY = "vaults:extra";

export function VaultsPage() {
  const user = useAccount((s) => s.snap.active?.user);
  const [list, setList] = useState<VaultInfo[]>([]);
  const [extra, setExtra] = useState<string[]>([]);
  const [add, setAdd] = useState("");
  const [sel, setSel] = useState<VaultInfo | null>(null);
  const [amt, setAmt] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const block = userSignBlocker();

  const load = async (ex = extra) => {
    setLoading(true);
    try {
      const l = await ipc.listVaults(ex);
      setList(l);
      setErr(null);
    } catch (e) {
      setErr(errorText(e));
    } finally {
      setLoading(false);
    }
  };
  useEffect(() => {
    let c = false;
    void ipc.getKv<string[]>(EXTRA_KEY).then(async (e) => {
      const ex = e ?? [];
      if (c) return;
      setExtra(ex);
      setLoading(true);
      try {
        const l = await ipc.listVaults(ex);
        if (!c) {
          setList(l);
          setErr(null);
        }
      } catch (err) {
        if (!c) setErr(errorText(err));
      } finally {
        if (!c) setLoading(false);
      }
    });
    return () => {
      c = true;
    };
  }, [user]);

  const select = async (v: VaultInfo) => {
    setSel(v);
    setSel(await ipc.vaultDetails(v.address).catch(() => v));
  };

  return (
    <div className="flex h-full min-h-0 gap-px bg-hairline">
      <div className="flex min-w-0 flex-1 flex-col bg-panel">
        <div className="flex items-center gap-2 px-3 py-2 hairline-b">
          <input
            value={add}
            onChange={(e) => setAdd(e.target.value)}
            placeholder={t("Vault-Adresse hinzufügen")}
            spellCheck={false}
            className="h-input w-96 rounded-control border border-hairline bg-elevated px-2 text-input outline-none focus:border-accent"
          />
          <Button
            variant="outline"
            disabled={!/^0x[0-9a-fA-F]{40}$/.test(add.trim())}
            onClick={() => {
              const ex = Array.from(new Set([...extra, add.trim().toLowerCase()]));
              setExtra(ex);
              setAdd("");
              void ipc.setKv(EXTRA_KEY, ex);
              void load(ex);
            }}
          >
            {t("Hinzufügen")}
          </Button>
          <Button variant="ghost" className="ml-auto" aria-label={t("Aktualisieren")} onClick={() => void load()}>
            <RefreshCw size={14} strokeWidth={1.75} />
          </Button>
        </div>
        <div className="min-h-0 flex-1 overflow-auto">
          {err && <Empty>{err}</Empty>}
          {!err && !loading && list.length === 0 && <Empty>{t("Keine Vaults gefunden. Adresse oben hinzufügen.")}</Empty>}
          {!err && list.length > 0 && (
            <table className="w-full text-data">
              <thead className="sticky top-0 bg-panel text-label text-muted">
                <tr className="h-row">
                  <th className="px-3 text-left font-normal">Name</th>
                  <th className="px-3 text-left font-normal">Leader</th>
                  <th className="px-3 text-right font-normal">APR</th>
                  <th className="px-3 text-right font-normal">TVL</th>
                  <th className="px-3 text-right font-normal">{t("Mein Anteil")}</th>
                  <th className="px-3 text-left font-normal">Status</th>
                </tr>
              </thead>
              <tbody>
                {list.map((v) => (
                  <tr key={v.address} onClick={() => void select(v)} className={`h-row hover:bg-hover ${sel?.address === v.address ? "bg-hover" : ""}`}>
                    <td className="px-3">{v.name}</td>
                    <td className="px-3 tnum text-secondary">{shortAddr(v.leader)}</td>
                    <td className={`px-3 text-right tnum ${signClass(v.aprPct)}`}>{fmtPct(v.aprPct)}</td>
                    <td className="px-3 text-right tnum">{fmtCompact(v.tvl, "$")}</td>
                    <td className="px-3 text-right tnum">{v.userEquity ? `$${fmtNum(v.userEquity, 2)}` : "–"}</td>
                    <td className="px-3 text-secondary">{v.isClosed ? t("geschlossen") : v.allowDeposits ? t("offen") : t("keine Einzahlungen")}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </div>
      <div className="flex w-96 flex-col gap-3 overflow-y-auto bg-panel p-4">
        {!sel ? (
          <Empty>{t("Vault auswählen")}</Empty>
        ) : (
          <>
            <span className="text-nav font-semibold">{sel.name}</span>
            <span className="tnum text-label text-muted">{sel.address}</span>
            {sel.description && <p className="text-data text-secondary">{sel.description}</p>}
            <Row label="APR" value={fmtPct(sel.aprPct)} />
            <Row label={t("Follower")} value={sel.followers} />
            <Row label={t("Mein Anteil")} value={sel.userEquity ? `$${fmtNum(sel.userEquity, 2)}` : "–"} />
            <Row label={t("Max. auszahlbar")} value={sel.maxWithdrawable ? `$${fmtNum(sel.maxWithdrawable, 2)}` : "–"} />
            {block && <p className="text-label text-warning">{block}</p>}
            <p className="text-label text-muted">
              {t(
                "Vault-Transfers sind L1-Aktionen des Hauptkontos. Die Wallet signiert dafür eine Nachricht mit Chain-ID 1337; manche Wallets lehnen das ab.",
              )}
            </p>
            <NumberInput label="USDC" value={amt} onChange={setAmt} />
            <div className="grid grid-cols-2 gap-2">
              <Button
                variant="primary"
                disabled={Boolean(block) || !amt || !sel.allowDeposits || sel.isClosed}
                onClick={async () => {
                  if (await runUserAction("Vault", { kind: "vaultTransfer", vault: sel.address, isDeposit: true, usd: amt })) {
                    setAmt("");
                    void load();
                  }
                }}
              >
                {t("Einzahlen")}
              </Button>
              <Button
                variant="outline"
                disabled={Boolean(block) || !amt || !sel.userEquity}
                onClick={async () => {
                  if (await runUserAction("Vault", { kind: "vaultTransfer", vault: sel.address, isDeposit: false, usd: amt })) {
                    setAmt("");
                    void load();
                  }
                }}
              >
                {t("Abziehen")}
              </Button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
