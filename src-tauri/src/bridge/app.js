(function () {
  "use strict";
  const token = location.hash.slice(1);
  history.replaceState(null, "", "/");
  const $ = (id) => document.getElementById(id);
  const status = (t, cls) => {
    const el = $("status");
    el.textContent = t;
    el.className = "status " + (cls || "");
  };
  const step = (n) => {
    ["s1", "s2", "s3"].forEach((id, i) => {
      $(id).className = i + 1 < n ? "done" : i + 1 === n ? "now" : "";
    });
  };
  async function post(path, body) {
    const r = await fetch(path, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(Object.assign({ token: token }, body || {})),
    });
    const j = await r.json().catch(() => ({}));
    if (!r.ok || j.error) throw new Error(j.error || "Fehler " + r.status);
    return j;
  }
  function provider() {
    const p = window.phantom && window.phantom.ethereum;
    return p && p.isPhantom ? p : null;
  }
  async function waitForPhantom() {
    for (let i = 0; i < 20; i++) {
      const p = provider();
      if (p) return p;
      await new Promise((r) => setTimeout(r, 150));
    }
    return null;
  }
  async function start() {
    if (!token) {
      status("Ungültiger Aufruf. Bitte aus LTX heraus starten.", "err");
      return;
    }
    try {
      const info = await post("/info");
      $("title").textContent = info.title;
      $("sub").textContent = info.summary;
    } catch (e) {
      status(e.message, "err");
      return;
    }
    const eth = await waitForPhantom();
    if (!eth) {
      status("Phantom wurde in diesem Browser nicht gefunden. Bitte die Phantom-Erweiterung installieren (Chrome oder Brave) und diese Seite neu laden.", "err");
      return;
    }
    step(1);
    $("go").disabled = false;
    $("go").onclick = async () => {
      $("go").disabled = true;
      let connected = false;
      try {
        status("Verbinde mit Phantom…");
        const accounts = await eth.request({ method: "eth_requestAccounts" });
        connected = true;
        const address = accounts && accounts[0];
        if (!address) throw new Error("Kein Konto freigegeben");
        const chainHex = await eth.request({ method: "eth_chainId" });
        step(2);
        status("Bitte in Phantom bestätigen…");
        const prep = await post("/prepare", { address: address, chainId: parseInt(chainHex, 16) });
        $("detail").textContent = prep.summary;
        $("detail").className = "detail show";
        const signature = await eth.request({ method: "eth_signTypedData_v4", params: [address, prep.typedData] });
        step(3);
        status("Wird an Hyperliquid gesendet…");
        const res = await post("/result", { signature: signature });
        step(4);
        status(res.message || "Erledigt.", "ok");
        $("cancel").textContent = "Fenster schließen";
        $("cancel").onclick = () => window.close();
      } catch (e) {
        const msg = (e && e.message) || String(e);
        if (!connected) {
          status(
            "Phantom hat keine Ethereum-Adresse freigegeben. Meldet Phantom „Nicht unterstütztes Konto“, ist das aktive Konto ein reines Solana-Konto " +
              "(z. B. per Solana-Private-Key importiert). In Phantom auf ein Konto aus einer Recovery-Phrase wechseln oder ein neues Konto anlegen, " +
              "unter Einstellungen → Aktive Netzwerke Ethereum einschalten und erneut verbinden.",
            "err",
          );
        } else {
          status(msg.includes("User rejected") ? "In Phantom abgelehnt." : msg, "err");
        }
        $("go").disabled = false;
      }
    };
    $("cancel").onclick = async () => {
      try {
        await post("/cancel");
      } catch (_) {}
      status("Abgebrochen. Du kannst dieses Fenster schließen.", "err");
      $("go").disabled = true;
    };
  }
  start();
})();
