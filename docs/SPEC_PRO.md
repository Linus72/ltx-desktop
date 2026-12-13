# LTX Pro: Spezifikation der Erweiterung (Phasen 18 bis 26)

Stand: 11.12.2026. Ergänzt `docs/SPEC.md`. Alle Regeln aus `CLAUDE.md` gelten unverändert weiter. Reihenfolge und Fortschritt stehen in `docs/PLAN_PRO.md`.

`docs/SPEC_EDGE.md` und `docs/PLAN_EDGE.md` existieren im Repo nicht (siehe `docs/DECISIONS.md` Nr. 14). Verbindlich für das Design sind deshalb die Tokens aus `docs/SPEC.md` Abschnitt 7 und die dort genannten Designs (Glas als Standard).

## 0. Grundsätze

- **Geld und Zeit in Rust.** Auslöselogik, Automationen, Algo-Orders, Screener-Fenster, Korrelationen, Telegram und Plugin-Rechte laufen im Core. Die UI zeigt an und schickt typisierte Commands.
- **Jede Order durch `risk::check`.** Das gilt ohne Ausnahme auch für Orders, die ein Stealth-Stop, eine Automation, eine TWAP- oder Iceberg-Slice, ein Pair- oder Carry-Leg oder ein Telegram-Befehl auslöst. Danach die Risiko-Engine (`trading::guard`); reduzierende Orders sind dort immer erlaubt.
- **Schlüssel** (Agent-Keys, Telegram-Bot-Token) nur im Rust-Prozess und im macOS-Schlüsselbund. Der Bot-Token wird wie der API-Wallet-Key direkt aus der Zwischenablage gelesen und erreicht den WebView nie.
- **Testnet ist Standard.** Claude sendet nie selbstständig Orders auf Mainnet.
- **Nichts fest einprogrammiert, was die API liefert**: Märkte, Hebel, Tick und Lot, Funding, Kontexte. Geldbeträge als `rust_decimal`, über die Grenze als String.
- **Persistenz in SQLite**, nie Schlüssel. Neue Tabellen: `pro_plans`, `pro_templates`, `pro_algos`, `pro_pairs`, `screener_filters`, `calendar`, `exec_records`, `plugins` (Details je Abschnitt).

### Doku-Prüfung (11.12.2026)

| Thema | Ergebnis |
|---|---|
| Trigger-Orders, `positionTpsl` | Wie in `docs/api/exchange-signing.md` §4.1. Trigger lösen auf den Mark-Preis aus. |
| Trailing-Stop | Exchange-Seite dokumentiert `trailingStop` mit `asset`, `isBuy`, `sz`, `reduceOnly`, `retracement` (`{"pct":"1.5%"}` oder `{"px":"…"}`), `activationPx` (String oder `null`), Antwort `{"oid":…}`. Nur Perps. FAQ: Wasserzeichen ist der beste Mark-Preis seit Aktivierung. |
| REST-Preise bei WS-Ausfall | `metaAndAssetCtxs` (Gewicht 20, mit `dex`) für Mark, Mid, Oracle; `l2Book` (Gewicht 2) als Ersatz für Mid. |
| HIP-4 Outcomes | Asset-ID `100000000 + 10 × outcome + side`, Coin `#<enc>`, Token `+<enc>`. Die Tick-/Lot-Seite nennt weiterhin keine Regeln für Outcomes. Daher nur lesend (Abschnitt 5.4). |
| Kerzen | `candleSnapshot`, Gewicht 20 plus 1 je 60 Kerzen, höchstens 5000 Kerzen pro Abruf. |

## 1. Phase 18: Stealth-Stops und Ausfallsicherheit

### 1.1 Stop-Modus

- `StopMode`: `Börse` (bisheriges Verhalten: Stop und TP liegen als Trigger-Orders an der Börse) oder `Stealth`.
- Pro Order wählbar im Order-Panel, Standard aus den Einstellungen (`pro.stopMode`, ab Werk `Börse`).
- Stealth gilt nur für Perps. Spot und Outcomes nutzen immer `Börse` (bzw. sind nicht handelbar).

### 1.2 Positionsplan

Für jede Position mit LTX-Stop führt der Core einen **Positionsplan** (`PositionPlan`, Tabelle `pro_plans`, je Netz und Konto):

| Feld | Bedeutung |
|---|---|
| `coin`, `marketId`, `isLong` | Position |
| `mode` | `exchange` oder `stealth` |
| `entry` | Einstieg (aus Fill bzw. Position) |
| `initialStop`, `stop` | lokaler Stop beim Einstieg und aktuell |
| `takeProfit` | lokales Ziel (Stealth) |
| `targets` | bis zu drei Teilziele (Bracket, Phase 19) |
| `emergency`, `emergencyOid` | Notfall-Stop an der Börse und dessen Order-ID |
| `source` | Preisquelle: `mark` (Standard), `mid`, `last` |
| `slippagePct` | Slippage-Grenze der Auslöse-Order |
| `state` | `pending` (wartet auf Fill), `active`, `triggered`, `materialized`, `closed` |
| `automations`, `log` | Regeln und Protokoll (Phase 19) |

Die UI bekommt Pläne als `ProState` über das globale Ereignis `ProChanged` und den Command `pro_state`.

### 1.3 Notfall-Stop

- Beim Eröffnen setzt der Core einen echten, positionsgebundenen Trigger-Stop (`grouping: "positionTpsl"`, `isMarket: true`, `r: true`, Slippage 10 % wie bei Market-TP/SL).
- Abstand: `pro.emergencyFactor` × Abstand Einstieg–lokaler Stop, Standard **2,0**.
- Er muss mindestens `pro.emergencyLiqGapPct` (Standard **1,0 %** des Einstiegs) vor dem geschätzten Liquidationspreis liegen. Sonst lehnt `risk::check` die Order ab.
- Platziert wird er sofort nach dem Fill: direkt aus der Order-Antwort (`filled`), spätestens beim nächsten Konto-Update (Teil-Fills, ruhende Limits).
- **Schutzwächter**: Eine Position mit Plan ohne bestätigten Notfall-Stop gilt als *ungeschützt*. Der Core setzt sofort nach (zwei Versuche). Schlägt das fehl, schließt er die Position reduce-only per Market und löst Alarm aus (Ton, Mitteilung, Telegram).

### 1.4 Risiko-Engine

- Die Regel „Pflicht-Stop an der Börse" (`requireStop`) bedeutet im Modus Stealth: **Pflicht-Notfall-Stop an der Börse plus lokaler Stop**. Ohne lokalen Stop oder ohne berechenbaren Notfall-Stop wird nicht signiert.
- Die Größe nach Risiko rechnet mit dem **lokalen** Stop (1 R = Abstand Einstieg–lokaler Stop × Größe).
- `risk::check` bekommt zusätzlich den Notfall-Stop: Es prüft Seite und Liquidationsabstand, rechnet den Verlust am Notfall-Stop in USD und in R und blockt, wenn er über `pro.emergencyMaxR` × 1 R liegt (Standard **2,5 R**). 1 R ist das Risiko der Regeln (`riskUsd`), ohne aktive Regeln das Risiko bis zum lokalen Stop.
- Die Vorschau zeigt Notfall-Stop, Verlust am Notfall-Stop (USD und R) und den Abstand zur Liquidation.

### 1.5 Stealth-Wächter

- Ein Rust-Task je Kern hält alle aktiven Pläne. Preisquellen: Mark und Mid aus dem Kontext-Strom (`pac`), letzter Trade aus `trades` (Abo nur für Märkte mit Plan und Quelle `last`).
- Auslösen: Long-Stop bei Preis ≤ Stop, Short-Stop bei Preis ≥ Stop; Ziel entsprechend umgekehrt. Bei einer Preislücke (Preis springt über den Stop hinweg) löst der Stop sofort aus.
- Die Auslöse-Order ist eine **reduce-only IOC-Limit-Order** mit Grenze Referenzpreis ± `slippagePct` (Standard 1 %), Größe = aktuelle Positionsgröße. Sie läuft durch `risk::check` (`closing: true`) und die Risiko-Engine.
- Teil-Fills: bis zu drei weitere Versuche mit frischem Referenzpreis. Bleibt ein Rest, bleibt der Notfall-Stop stehen und es gibt Alarm.
- Nach dem vollständigen Schließen storniert der Core den Notfall-Stop (falls die Börse ihn nicht schon entfernt hat).

### 1.6 Materialisieren

Stealth-Stops werden in echte Börsen-Stops umgewandelt (Stop und Ziel als `positionTpsl`, danach Notfall-Stop storniert, Plan-Modus `exchange`):

1. beim Beenden der App (vor dem Beenden, höchstens 8 s),
2. vor dem Ruhezustand (`NSWorkspaceWillSleepNotification`),
3. nach einem WebSocket-Ausfall von mehr als `pro.materializeAfterSecs` (Standard **30 s**), sobald wieder eine Verbindung steht,
4. per Knopf (einzeln oder alle).

Während eines WebSocket-Ausfalls fragt der Core die Preise aller Märkte mit Plan alle 3 s per REST ab (`metaAndAssetCtxs` je DEX) und prüft weiter. Nach der Wiederverbindung prüft er zuerst Preis gegen Stop und löst gegebenenfalls aus, erst dann wird materialisiert.

### 1.7 Wachhalten

- Solange eine Position, ein Plan oder ein lokaler Auftrag (Algo) offen ist, hält der Core eine IOKit-Power-Assertion (`PreventUserIdleSystemSleep`). Sonst gibt er sie frei.
- Hinweis in der UI: Ein zugeklapptes MacBook schläft in der Regel trotzdem. Dann schützt der Notfall-Stop.

### 1.8 Neustart

Nach dem Start (Konto aktiv) gleicht der Core offene Positionen gegen Pläne ab: Pläne ohne Position werden geschlossen, Positionen ohne Stop (weder lokal noch an der Börse) werden gemeldet (Hinweis, Mitteilung).

### 1.9 Oberfläche

- Order-Panel: Umschalter Stop-Modus, Notfall-Stop und Verlust am Notfall-Stop in der Vorschau.
- Chart: Stop-Linie mit Kennzeichen „lokal" oder „Börse", Notfall-Stop als eigene dünne Linie, lokales Ziel.
- Statusleiste: „geschützt" oder „ungeschützt (n)".
- Alarm mit Ton und Mitteilung bei Verbindungsabbruch mit offener Position.
- Einstellungen „Stops": Standard-Modus, Quelle, Slippage, Notfall-Faktor, Liquidationsabstand, Grenze in R, N Sekunden, Hinweis zum zugeklappten MacBook, Knopf „Alle materialisieren".

## 2. Phase 19: Trade-Automationen

### 2.1 Regeln

Je Position (im Plan) und als Vorlage speicherbar (`pro_templates`):

| Regel | Parameter | Standard |
|---|---|---|
| Einstand | bei +x R, Puffer in bps für Gebühren | 1 R, 10 bps |
| Teilverkäufe | Liste (bei x R, y % der Ausgangsgröße) | 50 % bei 1 R, 25 % bei 2 R |
| Trailing | Abstand in %, ATR-Vielfaches (ATR 14, Intervall wählbar) oder letztes Swing-Hoch/-Tief (Lookback n Kerzen) | aus |
| Zeit-Stop | schließen nach n Minuten ohne +x R | aus |

R einer Position = Abstand Einstieg–Anfangs-Stop.

### 2.2 Trailing

- Modus Börse: Prozent-Trailing als nativer `trailingStop` (`retracement.pct`), ATR als `retracement.px` (Abstand beim Start). Swing-Trailing gibt es nativ nicht; es wird lokal berechnet und zieht den Börsen-Stop per `batchModify` nach.
- Modus Stealth: immer lokal.

### 2.3 Nur enger

- Jede Stop-Änderung einer Automation läuft durch eine zentrale Funktion, die nur Verschiebungen in Gewinnrichtung zulässt. Weiter weg wird nie geschoben.
- Der Notfall-Stop zieht nur in groben Stufen nach: Er folgt dem lokalen Stop im ursprünglichen Abstand, aber erst wenn sich der neue Stand um mindestens 1 R verbessert. Der erste Schritt erfolgt, wenn der lokale Stop den Einstand erreicht.

### 2.4 Bracket

- Ein Ticket: Einstieg, Stop und bis zu drei Ziele (Preis, Anteil in %). Summe der Anteile ≤ 100 %.
- Modus Börse: Ziele als reduce-only Take-Profit-Trigger mit Teilgröße, Stop positionsgebunden. Modus Stealth: Ziele lokal.
- Wird ein Ziel gefüllt, passt der Core die übrigen Teile an (Restgröße); ist die Position zu, storniert er alle Gegenstücke.

### 2.5 Protokoll und Journal

Jede Auslösung (Einstand, Teilverkauf, Trailing-Schritt, Zeit-Stop, Ziel, Stealth-Stop, Notfall-Stop) landet im Protokoll des Plans und als Notiz im Journal-Trade.

### 2.6 Oberfläche

Abschnitt „Automationen" im Order-Panel (Vorlage wählen, Regeln anpassen) und in der Positionszeile (aktive Regeln, Protokoll, Materialisieren).

## 3. Phase 20: Screener

- Seite „Screener" über alle Märkte: Perps aller DEXs (auch HIP-3) und Spot. Daten aus `pac`/`sac` (Kontexte), `predictedFundings`, `candleSnapshot`. Keine veralteten Typen (`allMids`, `allDexsAssetCtxs`).
- Spalten: Preis, Änderung 5 min / 1 h / 24 h, Volumen 24 h, relatives Volumen, Funding aktuell und vorhergesagt, OI und OI-Änderung 1 h, Abstand zum 24-h-Hoch und -Tief, Abstand Mark zu Oracle, maximaler Hebel.
- **Ringpuffer pro Markt** im Core, eine Probe pro Minute (Preis, 24-h-Volumen, OI), 25 Stunden tief. Die 5-min-Änderung nutzt zusätzlich die letzte Probe vor 5 Minuten aus einem feineren 10-s-Puffer.
- **24-h-Hoch/-Tief und relatives Volumen** brauchen Kerzen: Ein Hintergrund-Task lädt 1-h-Kerzen (25 Stück) Markt für Markt mit eigenem Gewichtsbudget (höchstens 300 Gewicht pro Minute, Perps nach Volumen zuerst) und frischt sie zyklisch auf. Live-Preise erweitern Hoch und Tief sofort.
- Relatives Volumen = Volumen der laufenden Stunde / Schnitt der 20 Stunden davor (aus den Kerzen). Bis die laufende Stunde nachgeladen ist, schätzt der Core sie aus der Änderung des 24-h-Volumens. Wo Daten fehlen, zeigt die Spalte „–".
- Fertige Filter: Volumensprung (rel. Volumen ≥ 3), Ausbruch aus der Range (Preis über 24-h-Hoch oder unter 24-h-Tief), Funding-Extrem (|Funding| ≥ 0,05 %/h), OI-Sprung (OI 1 h ≥ +10 %), neu gelistet (7 Tage). Eigene Filter aus Bedingungen (Spalte, Vergleich, Wert, verknüpft mit UND) kombinierbar und speicherbar (`screener_filters`).
- Nur Änderungen gehen an die UI (Kanal, höchstens 2 Pakete pro Sekunde). Die Tabelle ist virtualisiert.
- Alarm pro Filter: Mitteilung und Telegram, wenn ein Markt neu in die Treffer kommt (je Markt höchstens alle 15 min).
- Klick auf eine Zeile öffnet den Markt im Trade-Fenster.

## 4. Phase 21: Lokales TWAP, Iceberg, Pair- und Carry-Ticket

### 4.1 Lokales TWAP

- Parameter: Gesamtgröße, Dauer, Anzahl Slices, Preisgrenze, Streuung ±x % (Größe und Abstand), maximaler Spread in bps, optional Stop (Modus wie 1.1).
- Jede Slice ist eine IOC-Limit-Order am besten Gegenpreis plus Slippage, gedeckelt durch die Preisgrenze.
- Pause, wenn der Spread über dem Maximum liegt oder der Preis jenseits der Preisgrenze liegt. Fortsetzung automatisch, sobald die Bedingung wieder passt.
- Die Gesamtorder wird einmal vorab geprüft (`risk::check` mit Gesamtgröße, Risiko-Engine), jede Slice zusätzlich einzeln.
- Hat der Auftrag einen Stop, entsteht nach dem ersten Fill ein Positionsplan (Notfall-Stop bzw. Börsen-Stop).

### 4.2 Iceberg

Sichtbare Größe, Gesamtgröße, Limitpreis, Nachlegen nach Fill, optional zufällige sichtbare Größe (±x %). Clips als GTC-Limit (optional ALO). Prüfung wie 4.1.

### 4.3 Persistenz

Laufende Aufträge liegen in `pro_algos`. Nach einem Neustart werden sie nicht automatisch fortgesetzt: Sie stehen als „pausiert (Neustart)" da, die UI fragt „Fortsetzen" oder „Abbrechen".

### 4.4 Pair-Ticket

- Long A / Short B (oder umgekehrt), Größe als Notional von A.
- Verhältnis: gleiches Notional oder beta-gewichtet (Beta von A gegen B aus 1-h-Renditen über 30 Tage).
- Chart des Verhältnisses A/B (Kerzen aus beiden Reihen, im Core berechnet).
- Stop je Leg in % vom Einstieg (Pflicht, wenn die Stop-Pflicht aktiv ist), im gewählten Stop-Modus.
- Beide Legs als IOC-Limit mit Slippage, nacheinander ohne Wartezeit. Nicht atomar: Füllt ein Leg nicht oder nur teilweise, gleicht der Core das andere sofort an (reduce-only zurück auf das gefüllte Verhältnis) oder schließt es und meldet das.
- Paare liegen in `pro_pairs`. PnL des Paars als eine Zeile (Summe der unrealisierten PnL beider Legs).

### 4.5 Carry-Ticket

- Spot kaufen und Perp shorten in einem Ticket, gleiche Basismenge.
- Nur für Märkte, die beides haben: kanonisches Spot-Paar gegen USDC, dessen Basis-Token genauso heißt wie der Perp auf dem ersten Perp-DEX.
- Anzeige: Basis (Perp-Mark gegen Spot-Mid, in %), Funding aktuell und vorhergesagt (annualisiert).
- Legs wie 4.4 mit Ausgleich. Das Spot-Leg hat keinen Stop (Spot kennt keine Börsen-Stops). Das Perp-Leg braucht bei aktiver Stop-Pflicht einen Stop wie jede andere Order, weil ein Short trotz Spot-Deckung liquidiert werden kann; das Ticket schlägt einen Stop mit Abstand vor der Liquidation vor. Die Stop-Pflicht wird nicht umgangen.

## 5. Phase 22: Neue Märkte

### 5.1 HIP-3-Handelszeiten

- Pflegbare Datei `hip3_sessions.json` im App-Datenordner (beim ersten Start mit leerer Zuordnung angelegt): Börsen-Sitzungen (Name, Zeitzone, Wochentage, Öffnung, Schluss, Feiertage als Liste) und eine Zuordnung Markt → Sitzung. LTX erfindet keine Zuordnungen und keine Feiertage.
- Kennzeichen „Referenzmarkt geschlossen" in Kopfzeile, Marktliste und Screener; Abstand Mark zu Oracle; Warnung vor Wochenend-Lücken (Freitag nach Schluss bis Montag zur Öffnung).
- Zuordnung in der UI änderbar (schreibt die Datei).

### 5.2 Terminkalender

- Lokale Liste (`calendar`): Zeit (UTC), Titel, Art (Quartalszahlen, CPI, FOMC, Sonstiges), betroffene Märkte (Liste oder alle).
- Import aus ICS (`VEVENT` mit `DTSTART`, `SUMMARY`, optional `CATEGORIES`) und CSV (`zeit;titel;art;märkte`). Keine erfundenen Termine, keine externe API.

### 5.3 Nachrichtensperre

Neue Regel der Risiko-Engine (mit Änderungssperre): x Minuten vor und y Minuten nach einem Termin keine neuen Positionen in den betroffenen Märkten. Einstellbar: warnen oder blocken.

### 5.4 Outcome-Märkte (HIP-4)

- Eigene Liste mit Fälligkeit, Wahrscheinlichkeit (Preis), Seiten.
- Positionen (Outcome-Tokens aus dem Spot-Guthaben) auf der Portfolio-Seite.
- Kein Hebel, kein Liquidationspreis.
- **Nur lesend.** Das Ticket (Ja/Nein, Preis als Wahrscheinlichkeit, maximaler Verlust = Einsatz) wird angezeigt, Senden bleibt gesperrt, weil die Doku keine Tick- und Lot-Regeln für Outcomes nennt. Vermerkt in den Notizen.

## 6. Phase 23: Auswertung

### 6.1 Ausführungsbericht

- Beim Signieren hält der Core pro Order Mid, Spread, Zeit und Ordertyp fest (`exec_records`, Schlüssel Order-ID aus der Antwort).
- Pro Fill: Slippage in bps und USD gegen den Mid beim Senden (positiv = schlechter), Maker oder Taker (`crossed`), Gebühr, Zeit bis zum Fill.
- Monatsübersicht: Gebühren, Funding, Slippage, Maker-Anteil, aufgeschlüsselt nach Markt, Ordertyp und Tageszeit (Stunde, Ortszeit).

### 6.2 Portfolio-Risiko

- Korrelationsmatrix der offenen Positionen aus 1-h-Kerzen über 30 Tage (log. Renditen), BTC-Beta je Position, beta-gewichtetes Netto-Exposure in USD.
- Neue Regel: korreliertes Gesamtrisiko. Für eine neue Order zählt der Core das Risiko aller offenen Positionen, die mit dem neuen Markt mindestens `corrThreshold` (Standard 0,7) in Risikorichtung korrelieren, plus das neue Risiko. Über `corrMaxR` (Standard 3 R): warnen oder blocken.

### 6.3 Steuer-Export

Fills, Gebühren, Funding-Zahlungen, Ein- und Auszahlungen als CSV, Zeitraum wählbar, Zeiten in UTC (ISO 8601). Ablage in `~/Downloads/LTX`. Formate einzelner Steuer-Tools nur nach deren aktueller Import-Doku (bisher keines). Hinweis im Dialog: keine Steuerberatung.

## 7. Phase 24: Fernbedienung und Sicherheit

### 7.1 Telegram

- Neuer erlaubter Host: `api.telegram.org` (nur HTTPS, nur aus dem Rust-Core, vom Besitzer am 11.12.2026 freigegeben). CSP bleibt unverändert.
- Bot-Token im Schlüsselbund (`com.ltx.terminal.telegram`), gelesen aus der Zwischenablage. Genau eine freigegebene Chat-ID in den Einstellungen. Nachrichten anderer Chats werden ignoriert.
- Ausgehendes Long-Polling (`getUpdates`, Timeout 25 s), kein Server, kein offener Port.
- Befehle: `/status`, `/positionen`, `/orders`, `/flat` (alles schließen, reduce-only; Bestätigung mit `/flat ok` innerhalb von 60 s), `/cancel` (alle Orders löschen), `/sperren` (Handel bis Ende des Handelstags sperren), `/hilfe`. Keine Befehle, die Positionen eröffnen, Limits ändern oder eine Sperre aufheben.
- Alarme aufs Handy: Stop ausgelöst, Notfall-Stop ausgelöst, Verbindung weg bei offener Position, Screener-Alarm, Tageslimit erreicht.

### 7.2 Touch ID

- `LocalAuthentication`, Richtlinie „Geräteeigentümer" (Touch ID mit Gerätepasswort als Rückfall).
- Pflicht für: Mainnet-Orders über `security.touchIdAboveUsd` (Standard 1000 USD), jede Änderung an Risiko-Limits und Regeln, den Wechsel von Testnet auf Mainnet (Freischalten und Umschalten), Hinzufügen oder Löschen eines Schlüssels (Konten mit Agent, Telegram-Token).
- Die Prüfung startet der Core selbst vor der Aktion; die UI kann sie nicht überspringen.

### 7.3 App-Sperre

Nach x Minuten ohne Eingabe (Standard 15, 0 = aus) sperrt sich die Oberfläche. Der Core lehnt dann jede Aktion aus der UI ab, bis Touch ID entsperrt. Stops, Automationen, Algos und Telegram laufen weiter.

## 8. Phase 25: Plugin-System (nur lesend)

- Plugins sind Ordner in `<App-Datenordner>/plugins/<id>/` mit `manifest.json`:

```json
{ "id": "sma-cross", "name": "SMA-Kreuzung", "version": "1.0.0", "api": 1,
  "type": "indicator", "entry": "index.html", "permissions": ["candles"] }
```

- Typen: `indicator` (bekommt Kerzen, liefert Linien und Marker) und `panel` (eigene Ansicht mit Marktdaten).
- Rechte: `candles`, `ticker` (Kontext des aktiven Markts), `markets` (Marktliste mit Kontexten), `book` (Orderbuch des aktiven Markts). Andere Rechte machen das Manifest ungültig.
- Sandbox: Das Plugin läuft in einem `<iframe sandbox="allow-scripts">` ohne `allow-same-origin` (eigener, undurchsichtiger Ursprung), geladen über das eigene URI-Schema `ltxplugin://`. Der Core liefert nur Dateien aus dem Plugin-Ordner (kein Pfad nach außen) und setzt eine CSP ohne Netzwerk (`connect-src 'none'`), ohne Formulare und ohne weitere Frames. Kein Zugriff auf Tauri-Commands, keine Schlüssel, keine Order-Befehle.
- Nachrichten-Schnittstelle v1 über `postMessage`: `{ltx: 1, type, data}`. Host → Plugin: `init`, `candles`, `ticker`, `markets`, `book`. Plugin → Host: `ready`, `lines`, `markers`. Der Host prüft Quelle, Version, Typ und Rechte; Daten gehen nur für erteilte Rechte hinaus.
- Rechte stehen im Manifest, werden beim Installieren angezeigt und müssen bestätigt werden. Plugins sind standardmäßig aus.
- Zwei Beispiel-Plugins im Repo (`plugins/examples/`) und `docs/PLUGINS.md`.

## 9. Phase 26: QA und Release

- Unit-Tests: Stealth-Auslöselogik inklusive Preislücken und Wiederverbindung, Materialisieren, Notfall-Stop-Berechnung, Automationen (nur enger, nie weiter), Slicing, Ausgleich der Pair-Legs, Screener-Fenster, Slippage-Rechnung, Korrelation und Beta, Telegram-Befehlsparser und Chat-ID-Prüfung, Rechteprüfung der Plugins.
- Testnet-Durchlauf jeder Funktion mit kleinen Größen, Ergebnisse in `docs/QA.md`.
- Ausfalltests auf Testnet: WLAN aus bei offener Stealth-Position, App hart beenden, Mac schlafen legen. Erwartung: Die Position bleibt durch den Notfall-Stop geschützt.
- Fehler beheben, `docs/PLAN_PRO.md` abhaken, Tag `v0.3.0`.

## 10. Lizenz

Alle Pro-Funktionen laufen nur mit einer gültigen LTX-Pro-Lizenz. Es gibt keinen Lizenzserver, weil die Netzwerkregel keinen weiteren Host erlaubt; die Prüfung ist offline.

- Format: `LTXPRO1.` + Base64url(JSON) + `.` + Base64url(Signatur). JSON: `product` = „LTX Pro", `v` = 1, `id`, `name`, `issued` (ms), `expires` (ms oder `null` für unbefristet), unbekannte Felder werden abgelehnt.
- Signatur: EIP-191 `personal_sign` über das JSON, geprüft per Adress-Wiederherstellung gegen die fest eingetragene Aussteller-Adresse (`license::ISSUER`). Der Schlüssel des Ausstellers liegt nur im Schlüsselbund des Besitzers (`com.ltx.terminal.license-issuer`) und wird mit `ltx-license keygen` erzeugt; Lizenzen stellt `ltx-license issue --name … [--days N | --until JJJJ-MM-TT]` aus. Aufruf: `cargo run --manifest-path src-tauri/Cargo.toml --example ltx-license -- <Befehl>`.
- Einsetzen: Einstellungen → Lizenz → „Aus Zwischenablage". Der Core liest die Zwischenablage selbst, prüft und legt die Lizenz im Schlüsselbund ab (`com.ltx.terminal.license`). Abgelaufene oder fremde Lizenzen werden abgelehnt.
- Freigeschaltet: Stealth-Stops, Automationen, Bracket-Ziele, Screener, lokales TWAP/Iceberg, Pair und Carry, HIP-3-Handelszeiten, Termine und Nachrichtensperre, Outcomes, Auswertung, Portfolio-Risiko, Steuer-Export, Telegram-Fernbedienung, Plugins.
- Immer frei: normaler Handel, Risiko-Engine, Journal, Touch ID, App-Sperre und das Materialisieren von Stops.
- Durchsetzung im Core: Der Command-Handler lehnt Pro-Commands ohne Lizenz ab, `place_order` lehnt Stealth, Automationen und Ziele ab, die Hintergrunddienste (Stealth-Modus, Automationen, Screener-Alarme, Nachrichtensperre, Telegram, Plugin-Auslieferung) prüfen die Lizenz selbst. Die Oberfläche blendet Pro-Bereiche aus und zeigt einen Hinweis mit Weg zur Lizenz.
- Ablauf oder Entfernen: Der Core prüft alle 30 s. Wird die Lizenz ungültig, legt er Stealth-Stops als echte Stops an die Börse, pausiert laufende Algo-Aufträge und meldet das.

## 11. Neue Einstellungen (Übersicht)

| Gruppe | Feld | Standard |
|---|---|---|
| `pro` | `stopMode` | `exchange` |
| `pro` | `triggerSource` | `mark` |
| `pro` | `stealthSlippagePct` | 1 |
| `pro` | `emergencyFactor` | 2 |
| `pro` | `emergencyLiqGapPct` | 1 |
| `pro` | `emergencyMaxR` | 2,5 |
| `pro` | `materializeAfterSecs` | 30 |
| `pro` | `keepAwake` | an |
| `pro` | `disconnectAlarm` | an |
| `security` | `touchIdAboveUsd` | 1000 |
| `security` | `lockAfterMin` | 15 |
| `telegram` | `enabled`, `chatId`, `alerts` | aus, leer, alle |
| `RiskRules` | `newsLock`, `newsBeforeMin`, `newsAfterMin`, `newsBlock` | aus, 15, 15, warnen |
| `RiskRules` | `corrLimit`, `corrMaxR`, `corrThreshold`, `corrBlock` | aus, 3, 0,7, warnen |
