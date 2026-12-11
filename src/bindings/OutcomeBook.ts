import type { OutcomePosition } from "./OutcomePosition";
import type { OutcomeRow } from "./OutcomeRow";

export type OutcomeBook = { rows: Array<OutcomeRow>, positions: Array<OutcomePosition>, tradingLocked: boolean, note: string, };
