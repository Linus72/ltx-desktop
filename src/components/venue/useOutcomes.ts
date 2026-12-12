import { useEffect, useState } from "react";
import type { OutcomeBook } from "../../bindings";
import { errorText, ipc } from "../../lib/ipc";
import { useLicensed } from "../../stores/license";

export function useOutcomes() {
  const [book, setBook] = useState<OutcomeBook | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const pro = useLicensed();
  useEffect(() => {
    if (!pro) {
      setBook(null);
      return;
    }
    let alive = true;
    const load = () =>
      ipc
        .outcomes()
        .then((b) => {
          if (!alive) return;
          setBook(b);
          setErr(null);
        })
        .catch((e) => {
          if (alive) setErr(errorText(e));
        });
    void load();
    const t = window.setInterval(load, 15_000);
    return () => {
      alive = false;
      window.clearInterval(t);
    };
  }, [pro]);
  return { book, err };
}

export function useOutcomePositions() {
  return useOutcomes().book?.positions ?? [];
}
