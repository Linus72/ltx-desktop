import SignClient from "@walletconnect/sign-client";
import { t } from "./i18n";

type Client = Awaited<ReturnType<typeof SignClient.init>>;

let client: Client | null = null;
let clientProject = "";

const CHAINS = ["eip155:42161", "eip155:421614", "eip155:1"];
const METHODS = ["eth_signTypedData_v4", "eth_sendTransaction", "personal_sign"];

export async function wcClient(projectId: string): Promise<Client> {
  if (client && clientProject === projectId) return client;
  client = await SignClient.init({
    projectId,
    relayUrl: "wss://relay.walletconnect.org",
    metadata: { name: "LTX", description: t("LTX Trading-Terminal"), url: "https://localhost", icons: [] },
  });
  clientProject = projectId;
  return client;
}

export interface WcSession {
  topic: string;
  address: string;
  chainId: number;
}

function toSession(s: { topic: string; namespaces: Record<string, { accounts: string[] }> }): WcSession | null {
  const acc = s.namespaces.eip155?.accounts?.[0];
  if (!acc) return null;
  const [, chain, address] = acc.split(":");
  return { topic: s.topic, address: (address ?? "").toLowerCase(), chainId: Number(chain) };
}

export function findSession(c: Client, address: string): WcSession | null {
  for (const s of c.session.getAll()) {
    const ws = toSession(s);
    if (ws && ws.address === address.toLowerCase()) return ws;
  }
  return null;
}

export async function connect(c: Client): Promise<{ uri: string; approved: Promise<WcSession> }> {
  const { uri, approval } = await c.connect({
    optionalNamespaces: { eip155: { chains: CHAINS, methods: METHODS, events: ["accountsChanged", "chainChanged"] } },
  });
  if (!uri) throw new Error(t("Keine WalletConnect-URI erhalten"));
  return {
    uri,
    approved: approval().then((s) => {
      const ws = toSession(s);
      if (!ws) throw new Error(t("Wallet hat kein EVM-Konto freigegeben"));
      return ws;
    }),
  };
}

export async function signTypedData(c: Client, s: WcSession, typedData: string): Promise<string> {
  const res = await c.request<string>({
    topic: s.topic,
    chainId: `eip155:${s.chainId}`,
    request: { method: "eth_signTypedData_v4", params: [s.address, typedData] },
  });
  return res;
}

export async function sendTransaction(c: Client, s: WcSession, tx: Record<string, string>): Promise<string> {
  return c.request<string>({
    topic: s.topic,
    chainId: `eip155:${s.chainId}`,
    request: { method: "eth_sendTransaction", params: [{ from: s.address, ...tx }] },
  });
}
