import type { OutcomeSide } from "./OutcomeSide";

export type OutcomeRow = { outcome: number, title: string, venue: string, quote: string, expiry: number | null, sides: Array<OutcomeSide>, volume: string | null, };
