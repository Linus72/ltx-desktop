# LTX-Plugins (API 1)

Plugins erweitern LTX um eigene Indikatoren und Panels. Sie sind **nur lesend**: Sie sehen Marktdaten nach ihren Rechten, aber kein Konto, keine Schlüssel, keine Orders und keine LTX-Befehle. Sie laufen abgeschottet ohne Netzwerk.

## Aufbau

Ein Plugin ist ein Ordner mit `manifest.json`, einer HTML-Einstiegsdatei und optional weiteren Dateien (JavaScript, CSS, Bilder, Schriften).

```
sma-cross/
  manifest.json
  index.html
  main.js
```

Installiert liegt es in `<App-Datenordner>/plugins/<id>/`. Den genauen Pfad zeigt *Einstellungen → Plugins*.

## Manifest

```json
{
  "id": "sma-cross",
  "name": "SMA-Kreuzung",
  "version": "1.0.0",
  "api": 1,
  "type": "indicator",
  "entry": "index.html",
  "permissions": ["candles"]
}
```

| Feld | Regel |
|---|---|
| `id` | 2 bis 40 Zeichen, nur `a`–`z`, `0`–`9` und `-`, beginnt mit Buchstabe oder Ziffer. Muss dem Ordnernamen entsprechen. |
| `name` | 1 bis 60 Zeichen. |
| `version` | Bis 20 Zeichen aus Buchstaben, Ziffern, `.`, `+` und `-`. |
| `api` | Immer `1`. |
| `type` | `indicator` oder `panel`. |
| `entry` | Relativer Pfad zu einer `.html`-Datei im Plugin-Ordner, ohne `..` und ohne versteckte Segmente. |
| `permissions` | Liste aus `candles`, `ticker`, `markets`, `book`. Jedes Recht höchstens einmal. |

Jedes andere Recht, ein falscher Typ oder eine andere API-Version macht das Manifest ungültig. `candles` gibt es in API 1 nur für `indicator`.

## Typen

- **indicator** läuft unsichtbar neben dem Chart der Trade-Seite. Es bekommt die Kerzen des Charts und liefert Linien und Marker, die LTX im Preisbereich zeichnet.
- **panel** erscheint als eigener Tab im unteren Bereich der Trade-Seite und zeigt eine eigene Ansicht mit Marktdaten.

## Rechte

| Recht | Daten |
|---|---|
| `candles` | Kerzen des Charts (höchstens 1500), bei neuen Kerzen höchstens einmal pro Sekunde. |
| `ticker` | Kontext des aktiven Markts: Mark, Mid, Oracle, Funding, Open Interest, 24-h-Werte. Höchstens zweimal pro Sekunde. |
| `markets` | Alle Märkte mit ihren Kontexten. Höchstens alle 2 Sekunden. |
| `book` | Die besten 20 Stufen des aktiven Markts. Höchstens viermal pro Sekunde. |

Die Rechte zeigt LTX beim Installieren an, sie müssen bestätigt werden. Nach der Installation ist das Plugin aus. Ändert ein Update die Rechte, fragt LTX beim Einschalten erneut.

## Sandbox

- Das Plugin läuft in `<iframe sandbox="allow-scripts">` ohne `allow-same-origin`, also mit eigenem, undurchsichtigem Ursprung. Kein Zugriff auf Cookies, Speicher oder die LTX-Oberfläche.
- Geladen wird über `ltxplugin://localhost/<id>/<datei>`. Der Core liefert nur reguläre Dateien aus dem Ordner des Plugins (keine Links, kein Pfad nach außen, höchstens 5 MB je Datei) und nur, solange das Plugin eingeschaltet ist.
- Jede Antwort trägt diese CSP: kein `connect-src` (kein `fetch`, kein WebSocket), keine Formulare, keine weiteren Frames, keine Worker. Skripte und Stile aus dem Plugin-Ordner und inline sind erlaubt.
- LTX-Befehle aus einem Plugin lehnt der Core ab.
- Erlaubte Dateitypen: `html`, `htm`, `js`, `mjs`, `css`, `json`, `svg`, `png`, `jpg`, `jpeg`, `gif`, `webp`, `woff`, `woff2`, `txt`. Beim Installieren höchstens 200 Dateien und 20 MB, versteckte Dateien werden übersprungen.

## Nachrichten

Alle Nachrichten gehen über `postMessage` und haben die Form `{ ltx: 1, type, data }`.

```js
function send(type, data) {
  parent.postMessage({ ltx: 1, type, data }, "*");
}

window.addEventListener("message", (e) => {
  if (e.source !== parent) return;
  const m = e.data;
  if (!m || m.ltx !== 1) return;
});

send("ready");
```

Das Plugin meldet sich mit `ready`. Erst dann schickt LTX `init` und danach die jeweils neuesten Daten. Der Host prüft Quelle, Version, Typ und Rechte; Daten gehen nur für erteilte Rechte hinaus.

Preise, Größen und andere Dezimalwerte kommen als **Strings**, damit keine Stellen verloren gehen. Zeiten sind Millisekunden seit 1970 (UTC).

### Host → Plugin

**`init`**

```json
{
  "api": 1,
  "id": "sma-cross",
  "permissions": ["candles"],
  "market": { "id": "perp:BTC", "coin": "BTC", "display": "BTC-USD", "kind": "perp", "pxDecimals": 1, "szDecimals": 5 },
  "theme": { "base": "#…", "panel": "#…", "elevated": "#…", "hairline": "#…", "primary": "#…", "secondary": "#…", "muted": "#…", "accent": "#…", "long": "#…", "short": "#…", "warning": "#…", "info": "#…" }
}
```

`market` ist `null`, solange kein Markt aktiv ist.

**`candles`** (Recht `candles`)

```json
{ "marketId": "perp:BTC", "interval": "1h", "candles": [{ "t": 1733900400000, "o": "97000", "h": "97500", "l": "96800", "c": "97300", "v": "12.5" }] }
```

Kommt bei jedem Markt- oder Intervallwechsel neu, die letzte Kerze wird laufend aktualisiert.

**`ticker`** (Recht `ticker`)

```json
{ "market": { "id": "perp:BTC", "coin": "BTC", "display": "BTC-USD", "kind": "perp", "pxDecimals": 1, "szDecimals": 5 }, "ctx": { "markPx": "97300", "midPx": "97301", "fundingPct": "0.0012", "oiUsd": "…" } }
```

`ctx` hat alle Felder des Marktkontexts von LTX (`markPx`, `midPx`, `oraclePx`, `prevDayPx`, `dayNtlVlm`, `dayBaseVlm`, `openInterest`, `funding`, `premium`, `circulatingSupply`, `changePct`, `fundingPct`, `oiUsd`); jedes kann `null` sein.

**`markets`** (Recht `markets`)

```json
[{ "id": "perp:BTC", "coin": "BTC", "display": "BTC-USD", "kind": "perp", "ctx": { "markPx": "97300" } }]
```

**`book`** (Recht `book`)

```json
{ "marketId": "perp:BTC", "bids": [{ "px": "97300", "sz": "1.2" }], "asks": [{ "px": "97301", "sz": "0.8" }], "mid": "97300.5", "spread": "1", "step": "1", "time": 1733900400123 }
```

### Plugin → Host

**`ready`**: ohne Daten. Darf erneut kommen (zum Beispiel nach einem Neuladen), LTX schickt dann `init` und die Daten noch einmal.

**`lines`** (nur `indicator`): ersetzt alle Linien des Plugins.

```json
{ "lines": [{ "id": "fast", "name": "SMA 10", "color": "#4C8DFF", "width": 2, "points": [{ "t": 1733900400000, "v": 97120.5 }] }] }
```

- Höchstens 8 Linien, je höchstens 5000 Punkte.
- `id`: 1 bis 32 Zeichen aus Buchstaben, Ziffern, `_` und `-`.
- `t` muss die Zeit einer Kerze sein und streng steigen, `v` eine endliche Zahl. Andere Punkte verwirft LTX.
- `color` als `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()` oder `rgba()`, sonst wählt LTX eine Farbe. `width` 1 bis 4.

**`markers`** (nur `indicator`): ersetzt alle Marker des Plugins.

```json
{ "markers": [{ "t": 1733900400000, "position": "below", "shape": "arrowUp", "color": "#2EBD85", "text": "Kreuz ↑" }] }
```

- Höchstens 500 Marker, `t` muss die Zeit einer Kerze sein.
- `position`: `above` oder `below`. `shape`: `arrowUp`, `arrowDown`, `circle`, `square`. `text` höchstens 24 Zeichen.

Mehr als 20 Nachrichten pro Sekunde verwirft LTX. Unbekannte Typen werden ignoriert.

## Installieren und Aktualisieren

1. *Einstellungen → Plugins → Plugin installieren* und den Plugin-Ordner wählen.
2. LTX prüft das Manifest und zeigt Typ, Rechte, Dateien und Größe.
3. Mit *Rechte bestätigen und installieren* kopiert LTX den Ordner. Das Plugin ist danach aus.
4. Einschalten. Indikatoren erscheinen sofort im Chart, Panels als Tab unten auf der Trade-Seite.

Ein Update installiert man genauso; es ersetzt die vorhandene Version. Löschen entfernt den Ordner und die Freigabe.

## Beispiele

Im Repo unter `plugins/examples/`:

- `sma-cross`: Indikator mit SMA 10 und SMA 30 und Markern an den Kreuzungen. Recht `candles`.
- `book-imbalance`: Panel mit dem Verhältnis von Geboten zu Angeboten in den besten 20 Stufen, dazu Mark und Funding. Rechte `book` und `ticker`.
