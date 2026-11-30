(function () {
  "use strict";
  const token = location.hash.slice(1);
  history.replaceState(null, "", "/");
  const $ = (id) => document.getElementById(id);
  const dict = {
    de: {
      loading: "Lade…",
      step1: "Phantom verbinden",
      step2: "Signatur bestätigen",
      step3: "An Hyperliquid senden",
      go: "Mit Phantom fortfahren",
      cancel: "Abbrechen",
      close: "Fenster schließen",
      fine: "Diese Seite läuft nur lokal auf deinem Mac (127.0.0.1). Dein privater Schlüssel verlässt Phantom nie.",
      error: "Fehler",
      badCall: "Ungültiger Aufruf. Bitte aus LTX heraus starten.",
      noPhantom:
        "Phantom wurde in diesem Browser nicht gefunden. Bitte die Phantom-Erweiterung installieren (Chrome oder Brave) und diese Seite neu laden.",
      connecting: "Verbinde mit Phantom…",
      noAccount: "Kein Konto freigegeben",
      confirm: "Bitte in Phantom bestätigen…",
      sending: "Wird an Hyperliquid gesendet…",
      done: "Erledigt.",
      noEth:
        "Phantom hat keine Ethereum-Adresse freigegeben. Meldet Phantom „Nicht unterstütztes Konto“, ist das aktive Konto ein reines Solana-Konto " +
        "(z. B. per Solana-Private-Key importiert). In Phantom auf ein Konto aus einer Recovery-Phrase wechseln oder ein neues Konto anlegen, " +
        "unter Einstellungen → Aktive Netzwerke Ethereum einschalten und erneut verbinden.",
      rejected: "In Phantom abgelehnt.",
      cancelled: "Abgebrochen. Du kannst dieses Fenster schließen.",
    },
    en: {
      loading: "Loading…",
      step1: "Connect Phantom",
      step2: "Confirm signature",
      step3: "Send to Hyperliquid",
      go: "Continue with Phantom",
      cancel: "Cancel",
      close: "Close window",
      fine: "This page runs only locally on your Mac (127.0.0.1). Your private key never leaves Phantom.",
      error: "Error",
      badCall: "Invalid request. Please start it from within LTX.",
      noPhantom:
        "Phantom was not found in this browser. Please install the Phantom extension (Chrome or Brave) and reload this page.",
      connecting: "Connecting to Phantom…",
      noAccount: "No account shared",
      confirm: "Please confirm in Phantom…",
      sending: "Sending to Hyperliquid…",
      done: "Done.",
      noEth:
        "Phantom did not share an Ethereum address. If Phantom reports “Unsupported account”, the active account is a Solana-only account " +
        "(e.g. imported from a Solana private key). In Phantom, switch to an account from a recovery phrase or create a new account, " +
        "turn on Ethereum under Settings → Active networks and connect again.",
      rejected: "Rejected in Phantom.",
      cancelled: "Cancelled. You can close this window.",
    },
  };
  let lang = (navigator.language || "").toLowerCase().startsWith("de") ? "de" : "en";
  const t = (k) => (dict[lang] && dict[lang][k]) || dict.de[k] || k;
  const apply = () => {
    document.documentElement.lang = lang;
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      el.textContent = t(el.getAttribute("data-i18n"));
    });
  };
  const status = (text, cls) => {
    const el = $("status");
    el.textContent = text;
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
    if (!r.ok || j.error) throw new Error(j.error || t("error") + " " + r.status);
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
    apply();
    if (!token) {
      status(t("badCall"), "err");
      return;
    }
    try {
      const info = await post("/info");
      if (info.lang === "en" || info.lang === "de") {
        lang = info.lang;
        apply();
      }
      $("title").textContent = info.title;
      $("sub").removeAttribute("data-i18n");
      $("sub").textContent = info.summary;
    } catch (e) {
      status(e.message, "err");
      return;
    }
    const eth = await waitForPhantom();
    if (!eth) {
      status(t("noPhantom"), "err");
      return;
    }
    step(1);
    $("go").disabled = false;
    $("go").onclick = async () => {
      $("go").disabled = true;
      let connected = false;
      try {
        status(t("connecting"));
        const accounts = await eth.request({ method: "eth_requestAccounts" });
        connected = true;
        const address = accounts && accounts[0];
        if (!address) throw new Error(t("noAccount"));
        const chainHex = await eth.request({ method: "eth_chainId" });
        step(2);
        status(t("confirm"));
        const prep = await post("/prepare", { address: address, chainId: parseInt(chainHex, 16) });
        $("detail").textContent = prep.summary;
        $("detail").className = "detail show";
        const signature = await eth.request({ method: "eth_signTypedData_v4", params: [address, prep.typedData] });
        step(3);
        status(t("sending"));
        const res = await post("/result", { signature: signature });
        step(4);
        status(res.message || t("done"), "ok");
        $("cancel").setAttribute("data-i18n", "close");
        $("cancel").textContent = t("close");
        $("cancel").onclick = () => window.close();
      } catch (e) {
        const msg = (e && e.message) || String(e);
        if (!connected) {
          status(t("noEth"), "err");
        } else {
          status(msg.includes("User rejected") ? t("rejected") : msg, "err");
        }
        $("go").disabled = false;
      }
    };
    $("cancel").onclick = async () => {
      try {
        await post("/cancel");
      } catch (_) {}
      status(t("cancelled"), "err");
      $("go").disabled = true;
    };
  }
  start();
})();
