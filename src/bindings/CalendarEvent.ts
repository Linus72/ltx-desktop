import type { EventKind } from "./EventKind";

export type CalendarEvent = { id: number, time: number, title: string, kind: EventKind, markets: Array<string>, };
