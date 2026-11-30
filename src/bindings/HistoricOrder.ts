import type { OpenOrder } from "./OpenOrder";

export type HistoricOrder = { order: OpenOrder, status: string, statusTime: number, };
