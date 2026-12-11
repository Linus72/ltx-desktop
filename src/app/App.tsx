import { useEffect } from "react";
import { TopNav } from "./TopNav";
import { StatusBar } from "./StatusBar";
import { PageOutlet } from "./PageOutlet";
import { bootstrap } from "./bootstrap";
import { Toasts } from "./Toasts";
import { CommandPalette } from "./CommandPalette";
import { TickerBar } from "./TickerBar";
import { ConnectionBanner } from "./ConnectionBanner";
import { Onboarding, useOnboarding } from "./Onboarding";
import { Tour } from "./Tour";
import { RiskNotice } from "./RiskNotice";
import { DesignIntro } from "./DesignIntro";
import { useSettings } from "../stores/settings";
import { useLock } from "../stores/lock";
import { LockScreen } from "../components/settings/SecuritySections";

export function App() {
  const settings = useSettings((s) => s.s);
  const forced = useOnboarding((s) => s.open);
  const locked = useLock((s) => s.locked);
  const showOnboarding = forced || (settings != null && !settings.onboarded);
  const showNotice = settings != null && !settings.riskNoticeAccepted;
  useEffect(() => {
    void bootstrap();
  }, []);
  return (
    <div className="ltx-app flex h-full flex-col bg-base">
      <TopNav />
      <TickerBar />
      <ConnectionBanner />
      <main className="min-h-0 flex-1">
        <PageOutlet />
      </main>
      <StatusBar />
      <Toasts />
      <CommandPalette />
      <Tour />
      {showOnboarding ? <Onboarding onClose={() => useOnboarding.getState().set(false)} /> : <DesignIntro />}
      {showNotice && <RiskNotice />}
      {locked && <LockScreen />}
    </div>
  );
}
