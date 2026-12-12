import { ipc } from "../lib/ipc";
import { useConnection } from "../stores/connection";
import { useMarkets } from "../stores/markets";
import { useNotices } from "../stores/notices";
import { useTrade } from "../stores/trade";
import { useAccount, EMPTY_SNAPSHOT } from "../stores/account";
import { onFills } from "./fills";
import { useSettings } from "../stores/settings";
import { installHotkeys } from "./hotkeys";
import { alarmSound, installFillSound } from "./sound";
import { usePro } from "../stores/pro";
import { useVenue } from "../stores/venue";
import { useAlgo } from "../stores/algo";
import { useAlerts } from "../stores/alerts";
import { reloadRiskSoon, useRisk } from "../stores/risk";
import { useUpdate } from "../stores/update";
import { installActivity, useLock } from "../stores/lock";
import { usePlugins } from "../stores/plugins";
import { useLicense } from "../stores/license";

let started = false;

export async function bootstrap() {
  if (started) return;
  started = true;
  installHotkeys();
  installFillSound();
  await ipc.appEvents((e) => {
    switch (e.type) {
      case "connection": {
        const prev = useConnection.getState().network;
        useConnection.setState(e.data);
        if (prev && prev !== e.data.network) {
          useAccount.getState().setSnap(EMPTY_SNAPSHOT);
          void useMarkets.getState().reload();
          void useAccount.getState().reloadAccounts();
          void useAlerts.getState().load();
        }
        break;
      }
      case "ctxs":
        useMarkets.getState().applyCtxs(e.data);
        break;
      case "universeChanged":
        void useMarkets.getState().reload();
        break;
      case "notice":
        useNotices.getState().push(e.data);
        break;
      case "account":
        useAccount.getState().setSnap(e.data.active ? e.data : EMPTY_SNAPSHOT);
        reloadRiskSoon();
        break;
      case "fills":
        onFills(e.data);
        break;
      case "alertsChanged":
        void useAlerts.getState().load();
        break;
      case "riskChanged":
        void useRisk.getState().load();
        break;
      case "journalChanged":
        useRisk.getState().bumpJournal();
        break;
      case "update":
        useUpdate.getState().set(e.data);
        break;
      case "pro":
        usePro.getState().set(e.data);
        break;
      case "algo":
        useAlgo.getState().set(e.data);
        break;
      case "alarm":
        alarmSound();
        useNotices.getState().push(e.data);
        break;
      case "license": {
        const was = useLicense.getState().pro;
        useLicense.getState().set(e.data);
        if (was !== (e.data.state === "valid")) {
          void useVenue.getState().load();
          void usePlugins.getState().load().catch(() => undefined);
          void usePro.getState().load();
          void useAlgo.getState().load();
        }
        break;
      }
      case "locked":
        useLock.getState().set(e.data);
        if (!e.data) {
          void useVenue.getState().load();
          void useRisk.getState().load();
        }
        break;
    }
  });
  await useLock.getState().load();
  await useLicense.getState().load();
  installActivity();
  await Promise.all([
    useTrade.getState().loadPrefs(),
    useMarkets.getState().reload(),
    useAccount.getState().reloadAccounts(),
    useSettings.getState().load(),
    useAlerts.getState().load(),
    useRisk.getState().load(),
    useRisk.getState().loadSetups(),
    useUpdate.getState().load(),
    usePro.getState().load(),
    useAlgo.getState().load(),
    useVenue.getState().load(),
    usePlugins.getState().load().catch(() => undefined),
  ]);
  window.setInterval(() => void useVenue.getState().load(), 60_000);
}
