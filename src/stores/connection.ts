import { create } from "zustand";
import type { ConnectionInfo } from "../bindings";

export const useConnection = create<ConnectionInfo>(() => ({
  status: "connecting",
  latencyMs: null,
  network: "testnet",
  stale: false,
  reconnects: 0,
  issue: null,
}));
