import { useId, useMemo, useState, useEffect } from "react";
import type { MarketKind } from "../../bindings";
import { useMarkets } from "../../stores/markets";
import { t } from "../../lib/i18n";

export function MarketField({
  label,
  value,
  onChange,
  kinds,
}: {
  label: string;
  value: string;
  onChange: (id: string) => void;
  kinds: MarketKind[];
}) {
  const id = useId();
  const markets = useMarkets((s) => s.markets);
  const list = useMemo(() => markets.filter((m) => !m.delisted && kinds.includes(m.kind)), [markets, kinds]);
  const current = list.find((m) => m.id === value);
  const [text, setText] = useState(current?.display ?? "");
  useEffect(() => setText(current?.display ?? ""), [current?.display]);
  return (
    <label className="flex h-input items-center gap-2 rounded-control border border-hairline bg-elevated px-2 focus-within:border-accent">
      <span className="shrink-0 text-label text-muted">{label}</span>
      <input
        list={id}
        value={text}
        placeholder={t("Markt suchen")}
        onChange={(e) => {
          setText(e.target.value);
          const m = list.find((x) => x.display.toLowerCase() === e.target.value.trim().toLowerCase());
          if (m) onChange(m.id);
        }}
        className="min-w-0 flex-1 bg-transparent text-right text-input outline-none placeholder:text-muted"
      />
      <datalist id={id}>
        {list.map((m) => (
          <option key={m.id} value={m.display} />
        ))}
      </datalist>
    </label>
  );
}
