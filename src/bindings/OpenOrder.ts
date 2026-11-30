
export type OpenOrder = { marketId: string, coin: string, oid: number, cloid: string | null, isBuy: boolean, limitPx: string, sz: string, origSz: string, filledSz: string, timestamp: number, orderType: string, tif: string | null, reduceOnly: boolean, isTrigger: boolean, triggerPx: string | null, triggerCondition: string, isPositionTpsl: boolean, };
