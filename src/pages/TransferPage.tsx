import { useState } from "react";
import { ConnectPrompt } from "../components/ConnectPrompt";
import { ArrowLeftRight } from "lucide-react";
import { runDeposit, runUserAction, userSignBlocker } from "../lib/walletActions";
import { fmtNum } from "../lib/format";
import { useAccount } from "../stores/account";
import { useMarkets } from "../stores/markets";
import { Button, NumberInput, Row, Segmented } from "../components/ui";
import { t } from "../lib/i18n";

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="flex flex-col gap-3 rounded-panel border border-hairline bg-panel p-4">
      <h3 className="text-nav font-semibold">{title}</h3>
      {children}
    </section>
  );
}

export function TransferPage() {
  const snap = useAccount((s) => s.snap);
  const dexs = useMarkets((s) => s.perpDexs);
  const [dir, setDir] = useState<"toSpot" | "toPerp">("toSpot");
  const [amt, setAmt] = useState("");
  const [src, setSrc] = useState("");
  const [dst, setDst] = useState("spot");
  const [dexAmt, setDexAmt] = useState("");
  const [dexToken, setDexToken] = useState("USDC");
  const [wAmt, setWAmt] = useState("");
  const [wDest, setWDest] = useState("");
  const [dAmt, setDAmt] = useState("");
  const [busy, setBusy] = useState(false);
  if (!snap.active) return <ConnectPrompt />;
  const block = userSignBlocker();
  const spotUsdc = snap.balances.find((b) => b.coin === "USDC");
  const run = async (fn: () => Promise<boolean>, reset: () => void) => {
    setBusy(true);
    if (await fn()) reset();
    setBusy(false);
  };
  const disabled = busy || Boolean(block);
  const dexOptions = [{ id: "", label: "Perp (Hyperliquid)" }, ...dexs.filter((d) => d.name).map((d) => ({ id: d.name, label: `Perp ${d.name}` })), { id: "spot", label: "Spot" }];

  return (
    <div className="h-full overflow-y-auto p-6">
      <div className="mx-auto flex max-w-3xl flex-col gap-4">
        {block && <div className="rounded-control border border-warning p-3 text-data text-warning">{block}</div>}
        <Section title="Perp ⇄ Spot">
          <Row label={t("Perp auszahlbar")} value={`${fmtNum(snap.summary.withdrawable, 2)} USDC`} />
          <Row label={t("Spot verfügbar")} value={`${fmtNum(spotUsdc?.available ?? "0", 2)} USDC`} />
          <Segmented
            value={dir}
            onChange={setDir}
            options={[
              { id: "toSpot", label: "Perp → Spot" },
              { id: "toPerp", label: "Spot → Perp" },
            ]}
          />
          <NumberInput label={t("Betrag")} value={amt} onChange={setAmt} suffix="USDC" />
          <Button
            variant="primary"
            disabled={disabled || !amt}
            title={block ?? undefined}
            onClick={() => run(() => runUserAction("Transfer", { kind: "usdClassTransfer", amount: amt, toPerp: dir === "toPerp" }), () => setAmt(""))}
          >
            <ArrowLeftRight size={14} strokeWidth={1.75} /> {t("Umbuchen")}
          </Button>
        </Section>

        <Section title={t("Zwischen Perp-DEXs (HIP-3)")}>
          <p className="text-data text-secondary">{t("Verschiebt das Collateral eines DEX. Nur der Collateral-Token des jeweiligen DEX ist erlaubt.")}</p>
          <div className="grid grid-cols-3 gap-2">
            <select value={src} onChange={(e) => setSrc(e.target.value)} className="h-input rounded-control border border-hairline bg-elevated px-2 text-input outline-none">
              {dexOptions.map((d) => (
                <option key={`s-${d.id}`} value={d.id}>
                  {t("von {dex}", { dex: d.label })}
                </option>
              ))}
            </select>
            <select value={dst} onChange={(e) => setDst(e.target.value)} className="h-input rounded-control border border-hairline bg-elevated px-2 text-input outline-none">
              {dexOptions.map((d) => (
                <option key={`d-${d.id}`} value={d.id}>
                  {t("nach {dex}", { dex: d.label })}
                </option>
              ))}
            </select>
            <input
              value={dexToken}
              onChange={(e) => setDexToken(e.target.value.toUpperCase())}
              placeholder="Token"
              className="h-input rounded-control border border-hairline bg-elevated px-2 text-input outline-none"
            />
          </div>
          <NumberInput label={t("Betrag")} value={dexAmt} onChange={setDexAmt} suffix={dexToken} />
          <Button
            variant="primary"
            disabled={disabled || !dexAmt || src === dst}
            onClick={() =>
              run(
                () => runUserAction("Transfer", { kind: "sendAsset", sourceDex: src, destinationDex: dst, token: dexToken, amount: dexAmt }),
                () => setDexAmt(""),
              )
            }
          >
            {t("Verschieben")}
          </Button>
        </Section>

        <Section title={t("Einzahlung (USDC über die Arbitrum-Bridge)")}>
          <p className="text-data text-secondary">
            {t(
              "Sendet USDC von der verbundenen Wallet auf Arbitrum an die Hyperliquid-Bridge. Gutgeschrieben wird der Absender. Mindestens 5 USDC, kleinere Beträge gehen verloren. Auf Testnet ist es der Test-Token USDC2 auf Arbitrum Sepolia.",
            )}
          </p>
          <NumberInput label={t("Betrag")} value={dAmt} onChange={setDAmt} suffix="USDC" />
          <Button variant="primary" disabled={disabled || !dAmt} onClick={() => run(() => runDeposit(dAmt), () => setDAmt(""))}>
            {t("Einzahlen")}
          </Button>
        </Section>

        <Section title={t("Auszahlung (auf Arbitrum)")}>
          <Row label={t("Auszahlbar")} value={`${fmtNum(snap.summary.withdrawable, 2)} USDC`} />
          <input
            value={wDest}
            onChange={(e) => setWDest(e.target.value)}
            placeholder={t("Zieladresse (leer = {address})", { address: snap.active.account.address })}
            spellCheck={false}
            className="h-input rounded-control border border-hairline bg-elevated px-2 text-input outline-none focus:border-accent"
          />
          <NumberInput label={t("Betrag")} value={wAmt} onChange={setWAmt} suffix="USDC" />
          <p className="text-label text-muted">{t("Gebühr 1 USDC, Dauer einige Minuten.")}</p>
          {snap.active.account.mode === "phantom" && (
            <p className="text-label text-warning">
              {t(
                "Achtung: Die Auszahlung landet auf Arbitrum. Phantom zeigt Arbitrum-Guthaben nicht an. Gib bei Bedarf die Adresse einer anderen EVM-Wallet an.",
              )}
            </p>
          )}
          <Button
            variant="primary"
            disabled={disabled || !wAmt}
            onClick={() =>
              run(
                () => runUserAction(t("Auszahlung"), { kind: "withdraw", destination: wDest.trim() || snap.active!.account.address, amount: wAmt }),
                () => setWAmt(""),
              )
            }
          >
            {t("Auszahlen")}
          </Button>
        </Section>
      </div>
    </div>
  );
}
