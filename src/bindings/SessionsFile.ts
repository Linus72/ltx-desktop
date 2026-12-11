import type { ExchangeSession } from "./ExchangeSession";

export type SessionsFile = { sessions: Array<ExchangeSession>, markets: { [key in string]?: string }, };
