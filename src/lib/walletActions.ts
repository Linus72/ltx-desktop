import type { UserAction } from "../bindings";
import { errorText, ipc } from "./ipc";
import { useAccount } from "../stores/account";
import { useSettings } from "../stores/settings";
import { useNotices } from "../stores/notices";

export function userSignBlocker(): string | null {
  const a = useAccount.getState().snap.active;
  if (!a) return "Kein Konto verbunden.";
  if (a.account.mode === "apiWallet") return "Eine API-Wallet darf diese Aktion nicht signieren. Dafür das Hauptkonto per WalletConnect verbinden.";
  if (a.account.mode === "readOnly") return "Nur-Lesen-Konto.";
  if (a.subAccount) return "Bitte zum Hauptkonto wechseln.";
  if (a.account.mode === "walletConnect" && !useSettings.getState().s?.reownProjectId) return "Reown-Project-ID fehlt in den Einstellungen.";
  return null;
}

async function session() {
  const a = useAccount.getState().snap.active!;
  const pid = useSettings.getState().s!.reownProjectId!;
  const wc = await import("./walletconnect");
  const c = await wc.wcClient(pid);
  const s = wc.findSession(c, a.account.address);
  if (!s) throw new Error("Keine aktive WalletConnect-Sitzung für dieses Konto. Bitte in den Einstellungen neu verbinden.");
  return { c, s, wc };
}

export async function runUserAction(title: string, action: UserAction): Promise<boolean> {
  const block = userSignBlocker();
  if (block) {
    useNotices.getState().push({ level: "warning", title, body: block });
    return false;
  }
  if (useAccount.getState().snap.active?.account.mode === "ledger") {
    try {
      useNotices.getState().push({ level: "info", title, body: "Bitte auf dem Ledger prüfen und bestätigen." });
      const msg = await ipc.ledgerUserAction(action);
      useNotices.getState().push({ level: "success", title, body: msg });
      return true;
    } catch (e) {
      useNotices.getState().push({ level: "error", title, body: errorText(e) });
      return false;
    }
  }
  if (useAccount.getState().snap.active?.account.mode === "phantom") {
    try {
      useNotices.getState().push({ level: "info", title, body: "Chrome wurde geöffnet. Bitte dort mit Phantom bestätigen." });
      const msg = await ipc.phantomUserAction(action);
      useNotices.getState().push({ level: "success", title, body: msg });
      return true;
    } catch (e) {
      useNotices.getState().push({ level: "error", title, body: errorText(e) });
      return false;
    }
  }
  try {
    const { c, s, wc } = await session();
    const req = await ipc.prepareUserAction(action, s.chainId);
    useNotices.getState().push({ level: "info", title, body: `Bitte in der Wallet bestätigen: ${req.summary}` });
    const sig = await wc.signTypedData(c, s, req.typedData);
    await ipc.submitUserAction(req.requestId, sig);
    useNotices.getState().push({ level: "success", title, body: req.summary });
    return true;
  } catch (e) {
    useNotices.getState().push({ level: "error", title, body: errorText(e) });
    return false;
  }
}

export async function runDeposit(amount: string): Promise<boolean> {
  const block = userSignBlocker();
  if (block) {
    useNotices.getState().push({ level: "warning", title: "Einzahlung", body: block });
    return false;
  }
  if (useAccount.getState().snap.active?.account.mode === "ledger") {
    try {
      useNotices.getState().push({ level: "info", title: "Einzahlung", body: `Bitte am Ledger prüfen und bestätigen: ${amount} USDC an die Hyperliquid-Bridge.` });
      const msg = await ipc.ledgerDeposit(null, amount);
      useNotices.getState().push({ level: "success", title: "Einzahlung", body: msg });
      return true;
    } catch (e) {
      useNotices.getState().push({ level: "error", title: "Einzahlung", body: errorText(e) });
      return false;
    }
  }
  if (useAccount.getState().snap.active?.account.mode === "phantom") {
    useNotices.getState().push({
      level: "warning",
      title: "Einzahlung",
      body: "Phantom unterstützt Arbitrum nicht. Bitte über eine andere Wallet per WalletConnect einzahlen oder die Hyperliquid-Einzahlung in der Phantom-App nutzen.",
    });
    return false;
  }
  try {
    const tx = await ipc.depositTx(amount);
    const { c, s, wc } = await session();
    useNotices.getState().push({ level: "info", title: "Einzahlung", body: `Bitte in der Wallet bestätigen: ${tx.summary}` });
    const hash = await wc.sendTransaction(c, { ...s, chainId: tx.chainId }, { to: tx.to, data: tx.data, value: tx.value });
    useNotices.getState().push({ level: "success", title: "Einzahlung gesendet", body: `Transaktion ${hash}. Gutschrift meist in unter einer Minute.` });
    return true;
  } catch (e) {
    useNotices.getState().push({ level: "error", title: "Einzahlung", body: errorText(e) });
    return false;
  }
}
