import type { Hotkey } from "./Hotkey";
import type { Network } from "./Network";
import type { ProSettings } from "./ProSettings";
import type { RemoteSettings } from "./RemoteSettings";
import type { RiskLimits } from "./RiskLimits";
import type { SecuritySettings } from "./SecuritySettings";

export type Settings = { network: Network, mainnetUnlocked: boolean, risk: RiskLimits, oneClick: boolean, slippagePct: string, hotkeys: Array<Hotkey>, fillSound: boolean, fillNotify: boolean, listingNotify: boolean, alertNotify: boolean, deadManSecs: number | null, reownProjectId: string | null, bookDepth: number, tapeMinUsd: string, feedFps: number, language: string, theme: string, density: string, upRed: boolean, showTicker: boolean, onboarded: boolean, accent: string | null, autoUpdate: boolean, dnsOverHttps: boolean, riskNoticeAccepted: boolean, pro: ProSettings, remote: RemoteSettings, security: SecuritySettings, };
