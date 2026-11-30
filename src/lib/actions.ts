import type { OrderResult } from "../bindings";
import { errorText } from "./ipc";
import { useNotices } from "../stores/notices";
import { fmtCore, useLatency } from "../stores/latency";
import { t } from "./i18n";

export async function act<T>(title: string, fn: () => Promise<T>): Promise<T | null> {
  const t0 = performance.now();
  try {
    const r = await fn();
    const totalMs = Math.round(performance.now() - t0);
    const res = r as unknown as OrderResult | undefined;
    if (res && typeof res === "object" && "ok" in res) {
      let body = res.message;
      if (res.exchangeMs > 0) {
        useLatency.getState().set({ coreUs: res.coreUs, exchangeMs: res.exchangeMs, totalMs, viaWs: res.viaWs });
        body = `${body} · ${totalMs} ms (Core ${fmtCore(res.coreUs)}, ${res.viaWs ? "WebSocket" : "HTTPS"})`;
      }
      useNotices.getState().push({ level: res.ok ? "success" : "error", title, body });
    } else {
      useNotices.getState().push({ level: "success", title, body: t("Erledigt") });
    }
    return r;
  } catch (e) {
    useNotices.getState().push({ level: "error", title, body: errorText(e) });
    return null;
  }
}
