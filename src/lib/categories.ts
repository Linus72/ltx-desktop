import { t } from "./i18n";

const LABELS: Record<string, string> = {
  stocks: "Aktien",
  indices: "Indizes",
  commodities: "Rohstoffe",
  crypto: "Krypto",
  fx: "Devisen",
  preipo: "Pre-IPO",
  rates: "Zinsen",
};

export const categoryLabel = (c: string) => {
  const l = LABELS[c.toLowerCase()];
  return l ? t(l) : c;
};
