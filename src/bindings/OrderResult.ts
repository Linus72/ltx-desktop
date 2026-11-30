import type { OrderStatusView } from "./OrderStatusView";

export type OrderResult = { statuses: Array<OrderStatusView>, ok: boolean, message: string, coreUs: number, exchangeMs: number, viaWs: boolean, };
