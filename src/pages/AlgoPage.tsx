import { useState } from "react";
import { Segmented } from "../components/ui";
import { AlgoTicket } from "../components/algo/AlgoTicket";
import { PairTicket } from "../components/algo/PairTicket";
import { CarryTicket } from "../components/algo/CarryTicket";

type Tab = "algo" | "pair" | "carry";

export function AlgoPage() {
  const [tab, setTab] = useState<Tab>("algo");
  return (
    <div className="flex h-full min-h-0 flex-col gap-3 bg-panel p-3 ltx-desk">
      <Segmented
        className="w-96"
        options={[
          { id: "algo", label: "TWAP & Iceberg" },
          { id: "pair", label: "Pair-Ticket" },
          { id: "carry", label: "Carry-Ticket" },
        ]}
        value={tab}
        onChange={setTab}
      />
      {tab === "algo" && <AlgoTicket />}
      {tab === "pair" && <PairTicket />}
      {tab === "carry" && <CarryTicket />}
    </div>
  );
}
