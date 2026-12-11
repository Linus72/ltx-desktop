const $ = (id) => document.getElementById(id);

function send(type, data) {
  parent.postMessage({ ltx: 1, type, data }, "*");
}

function fmt(n, digits) {
  return Number.isFinite(n) ? n.toLocaleString("de-DE", { minimumFractionDigits: digits, maximumFractionDigits: digits }) : "–";
}

function applyTheme(t) {
  if (!t) return;
  for (const [k, v] of Object.entries(t)) {
    if (typeof v === "string") document.documentElement.style.setProperty(`--${k}`, v);
  }
}

function market(m) {
  if (m) $("market").textContent = m.display;
}

function ticker(d) {
  market(d.market);
  const ctx = d.ctx;
  $("mark").textContent = `Mark ${ctx?.markPx ?? "–"}`;
  $("funding").textContent = ctx?.fundingPct != null ? `Funding ${fmt(Number(ctx.fundingPct), 4)} %/h` : "Funding –";
}

function sum(levels) {
  return levels.reduce((s, l) => s + Number(l.px) * Number(l.sz), 0);
}

function book(b) {
  const bid = sum(b.bids);
  const ask = sum(b.asks);
  const total = bid + ask;
  const share = total > 0 ? bid / total : 0.5;
  $("bid").style.width = `${(share * 100).toFixed(1)}%`;
  $("bidSum").textContent = `${fmt(bid, 0)} $`;
  $("askSum").textContent = `${fmt(ask, 0)} $`;
  const ratio = share * 2 - 1;
  $("ratio").textContent = `${ratio >= 0 ? "+" : ""}${fmt(ratio * 100, 1)} %`;
  $("ratio").style.color = ratio >= 0 ? "var(--long)" : "var(--short)";
  $("spread").textContent = b.spread != null ? `Spread ${b.spread}` : "Spread –";
  $("levels").textContent = `${Math.min(b.bids.length, b.asks.length)} Stufen`;
}

window.addEventListener("message", (e) => {
  if (e.source !== parent) return;
  const m = e.data;
  if (!m || m.ltx !== 1) return;
  if (m.type === "init") {
    applyTheme(m.data.theme);
    market(m.data.market);
  }
  if (m.type === "ticker") ticker(m.data);
  if (m.type === "book") book(m.data);
});

send("ready");
