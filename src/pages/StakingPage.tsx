import { useEffect, useState } from "react";
import type { StakingState } from "../bindings";
import { errorText, ipc } from "../lib/ipc";
import { fmtDateTime, fmtNum, fmtPct, shortAddr } from "../lib/format";
import { runUserAction, userSignBlocker } from "../lib/walletActions";
import { useAccount } from "../stores/account";
import { Button, Empty, NumberInput, Row } from "../components/ui";

export function StakingPage() {
  const user = useAccount((s) => s.snap.active?.user);
  const hype = useAccount((s) => s.snap.balances.find((b) => b.coin === "HYPE"));
  const [st, setSt] = useState<StakingState | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [val, setVal] = useState("");
  const [amt, setAmt] = useState("");
  const [moveAmt, setMoveAmt] = useState("");
  const block = userSignBlocker();
  const load = () =>
    ipc
      .stakingState()
      .then((s) => {
        setSt(s);
        setErr(null);
      })
      .catch((e) => setErr(errorText(e)));
  useEffect(() => {
    void load();
  }, [user]);
  if (err) return <Empty>{err}</Empty>;
  if (!st) return <Empty>Lade Staking-Daten…</Empty>;
  const name = (a: string) => st.validators.find((v) => v.address === a)?.name || shortAddr(a);
  const done = (ok: boolean, reset: () => void) => {
    if (ok) {
      reset();
      void load();
    }
  };

  return (
    <div className="flex h-full min-h-0 gap-px bg-hairline">
      <div className="flex min-w-0 flex-1 flex-col bg-panel">
        <div className="flex h-8 items-center px-3 text-data hairline-b">Validatoren</div>
        <div className="min-h-0 flex-1 overflow-auto">
          <table className="w-full text-data">
            <thead className="sticky top-0 bg-panel text-label text-muted">
              <tr className="h-row">
                <th className="px-3 text-left font-normal">Name</th>
                <th className="px-3 text-right font-normal">Stake (HYPE)</th>
                <th className="px-3 text-right font-normal">Provision</th>
                <th className="px-3 text-right font-normal">APR (Woche)</th>
                <th className="px-3 text-right font-normal">Uptime</th>
                <th className="px-3 text-left font-normal">Status</th>
              </tr>
            </thead>
            <tbody>
              {st.validators.map((v) => (
                <tr key={v.address} onClick={() => setVal(v.address)} className={`h-row hover:bg-hover ${val === v.address ? "bg-hover" : ""}`}>
                  <td className="px-3">{v.name || shortAddr(v.address)}</td>
                  <td className="px-3 text-right tnum">{fmtNum(v.stake, 0)}</td>
                  <td className="px-3 text-right tnum">{fmtPct(v.commissionPct, 2, false)}</td>
                  <td className="px-3 text-right tnum">{fmtPct(v.aprPct, 2, false)}</td>
                  <td className="px-3 text-right tnum">{fmtPct(v.uptimePct, 2, false)}</td>
                  <td className={`px-3 ${v.isJailed ? "text-short" : v.isActive ? "text-long" : "text-secondary"}`}>
                    {v.isJailed ? "gesperrt" : v.isActive ? "aktiv" : "inaktiv"}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {st.validators.length === 0 && <Empty>Keine Validatoren</Empty>}
        </div>
      </div>
      <div className="flex w-96 flex-col gap-3 overflow-y-auto bg-panel p-4">
        {!user ? (
          <Empty>Kein Konto verbunden</Empty>
        ) : (
          <>
            <span className="text-nav font-semibold">Mein Staking</span>
            <Row label="Spot-HYPE" value={fmtNum(hype?.available ?? "0")} />
            <Row label="Delegiert" value={fmtNum(st.delegated)} />
            <Row label="Nicht delegiert" value={fmtNum(st.undelegated)} />
            <Row label="Auszahlung ausstehend" value={`${fmtNum(st.pendingWithdrawal)} (${st.nPending})`} />
            <Row label="Rewards gesamt" value={fmtNum(st.rewardsTotal)} />
            {st.delegations.map((d) => (
              <Row key={d.validator} label={name(d.validator)} value={`${fmtNum(d.amount)} · bis ${fmtDateTime(d.lockedUntil)}`} />
            ))}
            {block && <p className="text-label text-warning">{block}</p>}
            <span className="mt-2 text-data text-primary">Spot ⇄ Staking-Konto</span>
            <NumberInput label="HYPE" value={moveAmt} onChange={setMoveAmt} />
            <div className="grid grid-cols-2 gap-2">
              <Button
                variant="outline"
                disabled={Boolean(block) || !moveAmt}
                onClick={async () => done(await runUserAction("Staking", { kind: "stakingDeposit", amount: moveAmt }), () => setMoveAmt(""))}
              >
                Auf Staking
              </Button>
              <Button
                variant="outline"
                disabled={Boolean(block) || !moveAmt}
                title="7 Tage Wartezeit"
                onClick={async () => done(await runUserAction("Staking", { kind: "stakingWithdraw", amount: moveAmt }), () => setMoveAmt(""))}
              >
                Zurück zu Spot
              </Button>
            </div>
            <span className="mt-2 text-data text-primary">Delegieren</span>
            <span className="text-label text-muted">Validator: {val ? name(val) : "in der Liste wählen"}</span>
            <NumberInput label="HYPE" value={amt} onChange={setAmt} />
            <div className="grid grid-cols-2 gap-2">
              <Button
                variant="primary"
                disabled={Boolean(block) || !amt || !val}
                onClick={async () =>
                  done(await runUserAction("Staking", { kind: "tokenDelegate", validator: val, amount: amt, isUndelegate: false }), () => setAmt(""))
                }
              >
                Delegieren
              </Button>
              <Button
                variant="outline"
                disabled={Boolean(block) || !amt || !val}
                onClick={async () =>
                  done(await runUserAction("Staking", { kind: "tokenDelegate", validator: val, amount: amt, isUndelegate: true }), () => setAmt(""))
                }
              >
                Abziehen
              </Button>
            </div>
            <p className="text-label text-muted">Delegationen sind einen Tag gesperrt.</p>
          </>
        )}
      </div>
    </div>
  );
}
