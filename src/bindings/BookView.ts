import type { BookLevel } from "./BookLevel";

export type BookView = { bids: Array<BookLevel>, asks: Array<BookLevel>, spread: string | null, spreadPct: string | null, mid: string | null, step: string, time: number, };
