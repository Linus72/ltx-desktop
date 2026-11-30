import type { AccountSummary } from "./AccountSummary";
import type { ActiveAccount } from "./ActiveAccount";
import type { ActiveAssetView } from "./ActiveAssetView";
import type { DexMargin } from "./DexMargin";
import type { FeeRates } from "./FeeRates";
import type { Fill } from "./Fill";
import type { FundingPayment } from "./FundingPayment";
import type { OpenOrder } from "./OpenOrder";
import type { Position } from "./Position";
import type { SpotBalance } from "./SpotBalance";
import type { TwapView } from "./TwapView";

export type AccountSnapshot = { active: ActiveAccount | null, summary: AccountSummary, margins: Array<DexMargin>, positions: Array<Position>, openOrders: Array<OpenOrder>, fills: Array<Fill>, fundings: Array<FundingPayment>, balances: Array<SpotBalance>, asset: ActiveAssetView | null, fees: FeeRates | null, twaps: Array<TwapView>, loading: boolean, error: string | null, };
