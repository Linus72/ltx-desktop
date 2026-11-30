const SEP = ",";

export function groupDigits(s: string): string {
  const neg = s.startsWith("-");
  const body = neg ? s.slice(1) : s;
  const [int = "0", frac] = body.split(".");
  const g = int.replace(/\B(?=(\d{3})+(?!\d))/g, SEP);
  return (neg ? "-" : "") + g + (frac != null ? "." + frac : "");
}

export function fixDp(s: string, dp: number): string {
  const neg = s.startsWith("-");
  const body = neg ? s.slice(1) : s;
  let [int = "0", frac = ""] = body.split(".");
  if (frac.length > dp) {
    const keep = frac.slice(0, dp);
    const next = Number(frac[dp] ?? "0");
    let digits = (int + keep).split("").map(Number);
    if (next >= 5) {
      let i = digits.length - 1;
      while (i >= 0) {
        if (digits[i]! < 9) {
          digits[i]! += 1;
          break;
        }
        digits[i] = 0;
        i--;
      }
      if (i < 0) digits = [1, ...digits];
    }
    const all = digits.join("");
    int = all.slice(0, all.length - dp) || "0";
    frac = dp > 0 ? all.slice(all.length - dp) : "";
  } else {
    frac = frac.padEnd(dp, "0");
  }
  const out = dp > 0 ? `${int}.${frac}` : int;
  return neg && /[1-9]/.test(out) ? "-" + out : out;
}

export function fmtNum(s: string | null | undefined, dp?: number): string {
  if (s == null || s === "") return "–";
  return groupDigits(dp == null ? s : fixDp(s, dp));
}

export function fmtCompact(s: string | null | undefined, prefix = ""): string {
  if (s == null || s === "") return "–";
  const n = Number(s);
  if (!Number.isFinite(n)) return "–";
  const a = Math.abs(n);
  const [v, u] =
    a >= 1e12 ? [n / 1e12, "T"] : a >= 1e9 ? [n / 1e9, "B"] : a >= 1e6 ? [n / 1e6, "M"] : a >= 1e3 ? [n / 1e3, "K"] : [n, ""];
  return `${prefix}${v.toFixed(2)}${u}`;
}

export function fmtPct(s: string | null | undefined, dp = 2, signed = true): string {
  if (s == null || s === "") return "–";
  const f = fixDp(s, dp);
  const pos = !f.startsWith("-") && /[1-9]/.test(f);
  return `${signed && pos ? "+" : ""}${f}%`;
}

export function arrow(s: string | null | undefined): string {
  if (!s) return "";
  if (s.startsWith("-")) return "▼ ";
  return /[1-9]/.test(s) ? "▲ " : "";
}

export function signClass(s: string | null | undefined): string {
  if (!s) return "text-secondary";
  if (s.startsWith("-")) return "text-short";
  return /[1-9]/.test(s) ? "text-long" : "text-secondary";
}

export function decimalsOf(s: string): number {
  const i = s.indexOf(".");
  return i < 0 ? 0 : s.length - i - 1;
}

export function fmtTime(ms: number, withSeconds = true): string {
  const d = new Date(ms);
  const p = (n: number) => String(n).padStart(2, "0");
  return withSeconds ? `${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}` : `${p(d.getHours())}:${p(d.getMinutes())}`;
}

export function fmtDateTime(ms: number): string {
  const d = new Date(ms);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${fmtTime(ms)}`;
}

export function shortAddr(a: string): string {
  return a.length > 12 ? `${a.slice(0, 6)}…${a.slice(-4)}` : a;
}
