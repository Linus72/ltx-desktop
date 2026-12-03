import type { Hotkey } from "../bindings";
import { useNav, type PageId } from "../stores/nav";
import { useSettings } from "../stores/settings";
import { useTrade } from "../stores/trade";
import { useOrderForm } from "../stores/orderForm";
import { useAccount } from "../stores/account";
import { ipc } from "../lib/ipc";
import { act } from "../lib/actions";
import { buildDraft } from "../components/trade/draft";
import { t } from "../lib/i18n";

export const ACTION_LABELS: Record<string, string> = {
  palette: "Befehlspalette",
  "page.perps": "Seite Perps",
  "page.spot": "Seite Spot",
  "page.markets": "Seite Markets",
  "page.portfolio": "Seite Portfolio",
  "page.orders": "Seite Orders",
  "focus.size": "Fokus Größe",
  "focus.price": "Fokus Preis",
  "order.buy": "Kaufen (aktuelles Formular)",
  "order.sell": "Verkaufen (aktuelles Formular)",
  "order.cancelAll": "Alle Orders im Markt stornieren",
  "order.closePosition": "Position im Markt schließen",
};

export function comboOf(e: KeyboardEvent): string | null {
  const k = e.key;
  if (["Meta", "Control", "Shift", "Alt"].includes(k)) return null;
  const parts: string[] = [];
  if (e.metaKey || e.ctrlKey) parts.push("Mod");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  parts.push(k.length === 1 ? k.toUpperCase() : k);
  return parts.join("+");
}

type Handler = () => void;
const extra = new Map<string, Handler>();

export function registerAction(action: string, fn: Handler) {
  extra.set(action, fn);
  return () => {
    extra.delete(action);
  };
}

function currentMarket(): string {
  const page = useNav.getState().page;
  const t = useTrade.getState();
  return page === "spot" ? t.spotId : t.perpId;
}

function run(action: string) {
  const custom = extra.get(action);
  if (custom) return custom();
  if (action.startsWith("page.")) return useNav.getState().go(action.slice(5) as PageId);
  if (action === "focus.size") return document.getElementById("order-size")?.focus();
  if (action === "focus.price") return document.getElementById("order-price")?.focus();
  const canTrade = useAccount.getState().snap.active?.canTrade;
  if (!canTrade) return;
  const marketId = currentMarket();
  if (action === "order.buy" || action === "order.sell") {
    const side = action === "order.buy" ? "buy" : "sell";
    const f = useOrderForm.getState();
    const pv = side === "buy" ? f.previews.buy : f.previews.sell;
    if (!pv || pv.errors.length) return;
    void act(t("Order (Hotkey)"), () => ipc.placeOrder(buildDraft(f, marketId, side)));
  }
  if (action === "order.cancelAll") void act(t("Storno (Hotkey)"), () => ipc.cancelAll(marketId));
  if (action === "order.closePosition") void act(t("Schließen (Hotkey)"), () => ipc.closePosition(marketId, "100"));
}

export function runAction(action: string) {
  run(action);
}

let installed = false;

export function installHotkeys() {
  if (installed) return;
  installed = true;
  window.addEventListener("keydown", (e) => {
    const combo = comboOf(e);
    if (!combo) return;
    const settings = useSettings.getState().s;
    if (!settings?.riskNoticeAccepted) return;
    const keys: Hotkey[] = settings.hotkeys;
    const hit = keys.find((h) => h.enabled && h.combo === combo);
    if (!hit) return;
    const inField = (e.target as HTMLElement)?.closest("input,textarea,select");
    if (inField && !combo.includes("Mod")) return;
    e.preventDefault();
    run(hit.action);
  });
}
