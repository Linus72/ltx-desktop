import { lazy, Suspense, type ReactNode } from "react";
import { useNav, type PageId } from "../stores/nav";
import { TradePage } from "../pages/TradePage";
import { ErrorBoundary } from "./ErrorBoundary";
import { t } from "../lib/i18n";
import { ProGate } from "../components/license/ProGate";

const MarketsPage = lazy(() => import("../pages/MarketsPage").then((m) => ({ default: m.MarketsPage })));
const AlgoPage = lazy(() => import("../pages/AlgoPage").then((m) => ({ default: m.AlgoPage })));
const CalendarPage = lazy(() => import("../pages/CalendarPage").then((m) => ({ default: m.CalendarPage })));
const OutcomesPage = lazy(() => import("../pages/OutcomesPage").then((m) => ({ default: m.OutcomesPage })));
const ReportPage = lazy(() => import("../pages/ReportPage").then((m) => ({ default: m.ReportPage })));
const ScreenerPage = lazy(() => import("../pages/ScreenerPage").then((m) => ({ default: m.ScreenerPage })));
const PortfolioPage = lazy(() => import("../pages/PortfolioPage").then((m) => ({ default: m.PortfolioPage })));
const OrdersPage = lazy(() => import("../pages/OrdersPage").then((m) => ({ default: m.OrdersPage })));
const FundingPage = lazy(() => import("../pages/FundingPage").then((m) => ({ default: m.FundingPage })));
const TransferPage = lazy(() => import("../pages/TransferPage").then((m) => ({ default: m.TransferPage })));
const VaultsPage = lazy(() => import("../pages/VaultsPage").then((m) => ({ default: m.VaultsPage })));
const StakingPage = lazy(() => import("../pages/StakingPage").then((m) => ({ default: m.StakingPage })));
const AlertsPage = lazy(() => import("../pages/AlertsPage").then((m) => ({ default: m.AlertsPage })));
const RiskJournalPage = lazy(() => import("../pages/RiskJournalPage").then((m) => ({ default: m.RiskJournalPage })));
const SettingsPage = lazy(() => import("../pages/SettingsPage").then((m) => ({ default: m.SettingsPage })));

const pages: Record<PageId, () => ReactNode> = {
  markets: () => <MarketsPage />,
  screener: () => (
    <ProGate what={t("Der Screener")}>
      <ScreenerPage />
    </ProGate>
  ),
  algo: () => (
    <ProGate what={t("Algo & Paare")}>
      <AlgoPage />
    </ProGate>
  ),
  kalender: () => (
    <ProGate what={t("Termine & Sitzungen")}>
      <CalendarPage />
    </ProGate>
  ),
  outcomes: () => (
    <ProGate what="Outcomes">
      <OutcomesPage />
    </ProGate>
  ),
  auswertung: () => (
    <ProGate what={t("Die Auswertung")}>
      <ReportPage />
    </ProGate>
  ),
  perps: () => <TradePage kind="perp" key="perp" />,
  spot: () => <TradePage kind="spot" key="spot" />,
  portfolio: () => <PortfolioPage />,
  orders: () => <OrdersPage />,
  funding: () => <FundingPage />,
  transfer: () => <TransferPage />,
  vaults: () => <VaultsPage />,
  staking: () => <StakingPage />,
  alerts: () => <AlertsPage />,
  risiko: () => <RiskJournalPage />,
  settings: () => <SettingsPage />,
};

export function PageOutlet() {
  const page = useNav((s) => s.page);
  return (
    <Suspense fallback={<div className="flex h-full items-center justify-center text-data text-muted">{t("Lade…")}</div>}>
      <ErrorBoundary key={page} label={t("Diese Seite")}>
        {pages[page]()}
      </ErrorBoundary>
    </Suspense>
  );
}
