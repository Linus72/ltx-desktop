import type { Automation } from "./Automation";
import type { DraftTarget } from "./DraftTarget";
import type { OrderKind } from "./OrderKind";
import type { ScaleParams } from "./ScaleParams";
import type { Side } from "./Side";
import type { SizeUnit } from "./SizeUnit";
import type { StopMode } from "./StopMode";
import type { Tif } from "./Tif";
import type { TpLevel } from "./TpLevel";
import type { TwapParams } from "./TwapParams";

export type OrderDraft = { marketId: string, side: Side, kind: OrderKind, tif: Tif, px: string | null, triggerPx: string | null, size: string | null, sizeUnit: SizeUnit, sizePct: string | null, reduceOnly: boolean, tp: string | null, sl: string | null, tps?: Array<TpLevel>, scale: ScaleParams | null, twap: TwapParams | null, setup?: string, stopMode?: StopMode, auto?: Automation, targets?: Array<DraftTarget>, };
