const FAST = 10;
const SLOW = 30;
let theme = null;

function send(type, data) {
  parent.postMessage({ ltx: 1, type, data }, "*");
}

function sma(values, n) {
  const out = [];
  let sum = 0;
  for (let i = 0; i < values.length; i++) {
    sum += values[i];
    if (i >= n) sum -= values[i - n];
    out.push(i >= n - 1 ? sum / n : null);
  }
  return out;
}

function points(times, values) {
  const out = [];
  values.forEach((v, i) => {
    if (v !== null && Number.isFinite(v)) out.push({ t: times[i], v });
  });
  return out;
}

function draw(candles) {
  const times = candles.map((c) => c.t);
  const closes = candles.map((c) => Number(c.c));
  const fast = sma(closes, FAST);
  const slow = sma(closes, SLOW);
  send("lines", {
    lines: [
      { id: "fast", name: `SMA ${FAST}`, color: theme?.info, width: 2, points: points(times, fast) },
      { id: "slow", name: `SMA ${SLOW}`, color: theme?.warning, width: 2, points: points(times, slow) },
    ],
  });
  const markers = [];
  for (let i = 1; i < candles.length; i++) {
    const a = fast[i - 1], b = slow[i - 1], c = fast[i], d = slow[i];
    if (a === null || b === null || c === null || d === null) continue;
    if (a <= b && c > d) markers.push({ t: times[i], position: "below", shape: "arrowUp", text: "Kreuz ↑" });
    if (a >= b && c < d) markers.push({ t: times[i], position: "above", shape: "arrowDown", text: "Kreuz ↓" });
  }
  send("markers", { markers });
}

window.addEventListener("message", (e) => {
  if (e.source !== parent) return;
  const m = e.data;
  if (!m || m.ltx !== 1) return;
  if (m.type === "init") theme = m.data.theme;
  if (m.type === "candles") draw(m.data.candles);
});

send("ready");
