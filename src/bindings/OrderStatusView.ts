
export type OrderStatusView = { "kind": "resting", oid: number, } | { "kind": "filled", oid: number, total_sz: string, avg_px: string, } | { "kind": "waiting", what: string, } | { "kind": "error", message: string, };
