const LABELS: Record<string, string> = {
  stocks: "Aktien",
  indices: "Indizes",
  commodities: "Rohstoffe",
  crypto: "Krypto",
  fx: "Devisen",
  preipo: "Pre-IPO",
  rates: "Zinsen",
};

export const categoryLabel = (c: string) => LABELS[c.toLowerCase()] ?? c;
