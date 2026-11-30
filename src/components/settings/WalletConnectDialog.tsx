import { useEffect, useState } from "react";
import QRCode from "qrcode";
import { Copy } from "lucide-react";
import { errorText, ipc } from "../../lib/ipc";
import { t } from "../../lib/i18n";
import { Button, Dialog } from "../ui";
import { useAccount } from "../../stores/account";

type Step = "init" | "scan" | "sign" | "submit" | "done" | "error";

export function WalletConnectDialog({ projectId, label, onClose }: { projectId: string; label: string; onClose: () => void }) {
  const [step, setStep] = useState<Step>("init");
  const [uri, setUri] = useState("");
  const [qr, setQr] = useState("");
  const [msg, setMsg] = useState("");

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const { connect, signTypedData, wcClient } = await import("../../lib/walletconnect");
        const c = await wcClient(projectId);
        const { uri, approved } = await connect(c);
        if (cancelled) return;
        setUri(uri);
        setQr(await QRCode.toDataURL(uri, { margin: 1, width: 240, color: { dark: "#0B0D0F", light: "#F5F6F2" } }));
        setStep("scan");
        const session = await approved;
        if (cancelled) return;
        setStep("sign");
        const req = await ipc.wcPrepareAgent(session.address, session.chainId, label);
        setMsg(req.summary);
        const sig = await signTypedData(c, session, req.typedData);
        if (cancelled) return;
        setStep("submit");
        const acc = await ipc.wcFinishAgent(req.requestId, sig);
        await ipc.activateAccount(acc.id);
        await useAccount.getState().reloadAccounts();
        setStep("done");
      } catch (e) {
        if (!cancelled) {
          setMsg(errorText(e));
          setStep("error");
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [projectId, label]);

  return (
    <Dialog title={t("Mit WalletConnect verbinden")} onClose={onClose} width={340}>
      {step === "init" && <p className="text-data text-secondary">{t("Verbindung wird vorbereitet…")}</p>}
      {step === "scan" && (
        <>
          <p className="text-data text-secondary">{t("QR-Code mit der Wallet scannen oder den Link in die Wallet kopieren.")}</p>
          {qr && <img src={qr} alt={t("WalletConnect-QR-Code")} className="mx-auto rounded-control" width={240} height={240} />}
          <Button variant="outline" onClick={() => void navigator.clipboard.writeText(uri)}>
            <Copy size={14} strokeWidth={1.75} /> {t("Link kopieren")}
          </Button>
        </>
      )}
      {step === "sign" && (
        <p className="text-data text-secondary">
          {t("Bitte in der Wallet bestätigen: {action}. LTX erzeugt dafür lokal einen neuen Agent-Key, der in der macOS-Keychain bleibt.", {
            action: msg || t("API-Wallet freigeben"),
          })}
        </p>
      )}
      {step === "submit" && <p className="text-data text-secondary">{t("Freigabe wird an Hyperliquid gesendet…")}</p>}
      {step === "done" && (
        <>
          <p className="text-data text-long">{t("Verbunden. LTX kann jetzt Orders für dieses Konto signieren.")}</p>
          <Button variant="primary" onClick={onClose}>
            {t("Fertig")}
          </Button>
        </>
      )}
      {step === "error" && (
        <>
          <p className="text-data text-short">{msg}</p>
          <Button variant="outline" onClick={onClose}>
            {t("Schließen")}
          </Button>
        </>
      )}
    </Dialog>
  );
}
