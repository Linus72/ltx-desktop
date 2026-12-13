# LTX Pro: Bauplan (Phasen 18 bis 26)

Anforderungen: `docs/SPEC_PRO.md`. Regeln: `CLAUDE.md`. Punkte der Reihe nach abarbeiten, ein Commit pro abgehaktem Punkt (Conventional Commits, Autor ist der Besitzer). Gepusht wird erst nach der Abnahme durch den Besitzer, nicht nach jeder Phase.

In den Phasen 18 bis 25: keine Tests, keine Screenshots. Am Ende jeder Phase genau einmal `cargo check` und `pnpm tsc --noEmit`, nur deren Fehler beheben. Alle Tests kommen in Phase 26.

Offene Punkte aus `docs/PLAN.md` werden nicht angefasst, außer eine Aufgabe hier braucht einen davon; dann wird genau dieser Punkt vorgezogen und dort abgehakt. Gibt die Doku etwas nicht her: nicht drumherum bauen, unter „Notizen" eintragen, weitermachen.

## Phase 18: Stealth-Stops und Ausfallsicherheit

- [x] Typen und Einstellungen: Stop-Modus, Preisquelle, Positionsplan, Pro-Einstellungen
- [x] Positionspläne in SQLite, Abgleich nach Neustart, Meldung bei Positionen ohne Stop
- [x] Risiko-Engine: Notfall-Stop in `risk::check` (Seite, Liquidationsabstand, Verlust in R), Stop-Pflicht als Notfall-Stop plus lokaler Stop, Vorschau
- [x] Order-Pfad Stealth: Einstieg ohne Börsen-Stop, Notfall-Stop sofort nach Fill, Schutzwächter (nachsetzen, sonst schließen und Alarm)
- [x] Stealth-Wächter: Mark/Mid/Last, reduce-only IOC mit Slippage-Grenze, lokales Ziel, REST-Preise bei WS-Ausfall, Preisprüfung nach Wiederverbindung
- [x] Materialisieren: beim Beenden, vor dem Ruhezustand, nach WS-Ausfall über N s, per Knopf
- [x] Wachhalten per IOKit Power Assertion
- [x] Oberfläche: Stop-Modus im Order-Panel und in den Einstellungen, Chart-Linien lokal/Börse/Notfall, Statusleiste geschützt/ungeschützt, Alarm bei Verbindungsabbruch
- [x] `cargo check` und `pnpm tsc --noEmit`

## Phase 19: Trade-Automationen

- [x] Typen, Vorlagen in SQLite, zentrale Regel „nur enger"
- [x] Einstand bei +x R, Teilverkäufe, Zeit-Stop
- [x] Trailing: nativ (`trailingStop`) im Modus Börse, lokal im Modus Stealth und für Swing, Notfall-Stop in groben Stufen
- [x] Bracket-Tickets mit bis zu drei Zielen, Gegenstücke anpassen oder löschen
- [x] Protokoll und Journal-Einträge je Auslösung
- [x] Oberfläche: Automationen im Order-Panel und in der Positionszeile
- [x] `cargo check` und `pnpm tsc --noEmit`

## Phase 20: Screener

- [x] Screener-Engine: Ringpuffer pro Markt, Fenster 5 min / 1 h / 24 h, OI-Änderung, Kerzen-Nachlader mit Gewichtsbudget
- [x] Filter (fertig und eigene, speicherbar), Alarm pro Filter
- [x] Änderungsstrom an die UI
- [x] Seite „Screener" mit virtualisierter Tabelle, Klick öffnet den Markt
- [x] `cargo check` und `pnpm tsc --noEmit`

## Phase 21: Lokales TWAP, Iceberg, Pair-Ticket

- [x] Algo-Engine: lokales TWAP mit Streuung, Pausen und Prüfung gesamt und je Slice
- [x] Iceberg
- [x] Persistenz, nach Neustart fragen statt fortsetzen
- [x] Pair-Ticket: Verhältnis (Notional oder Beta), Leg-Ausgleich, Verhältnis-Chart, Paar-PnL
- [x] Carry-Ticket: Basis und Funding
- [x] Oberfläche: Algo-Aufträge, Pair- und Carry-Ticket
- [x] `cargo check` und `pnpm tsc --noEmit`

## Phase 22: Neue Märkte

- [x] HIP-3-Handelszeiten: Konfigurationsdatei, Kennzeichen, Mark-Oracle-Abstand, Wochenend-Warnung
- [x] Terminkalender mit ICS- und CSV-Import
- [x] Risiko-Regel Nachrichtensperre (warnen oder blocken)
- [x] Outcome-Märkte: Liste mit Fälligkeit, Positionen im Portfolio, Ticket nur lesend
- [x] Oberfläche: Kalender, Kennzeichen, Zuordnung der Handelszeiten
- [x] `cargo check` und `pnpm tsc --noEmit`

## Phase 23: Auswertung

- [x] Ausführungsdaten beim Signieren, Auswertung je Fill
- [x] Monatsübersicht nach Markt, Ordertyp und Tageszeit
- [x] Portfolio-Risiko: Korrelationsmatrix, BTC-Beta, beta-gewichtetes Exposure
- [x] Risiko-Regel korreliertes Gesamtrisiko
- [x] Steuer-Export als CSV
- [x] Oberfläche: Seite „Auswertung"
- [x] `cargo check` und `pnpm tsc --noEmit`

## Phase 24: Fernbedienung und Sicherheit

- [x] Telegram: Token im Schlüsselbund, Chat-ID, Long-Polling, Host freigeben
- [x] Telegram-Befehle mit Bestätigung für `/flat`
- [x] Alarme aufs Handy
- [x] Touch ID für Mainnet-Orders über Grenze, Risiko-Limits, Netzwechsel, Schlüssel
- [x] App-Sperre nach Inaktivität
- [x] Oberfläche: Einstellungen „Fernbedienung" und „Sicherheit", Sperrbildschirm
- [x] `cargo check` und `pnpm tsc --noEmit`

## Phase 25: Plugin-System (nur lesend)

- [x] Manifest, Rechteprüfung, Plugin-Ordner, Standard aus
- [x] Sandbox: URI-Schema `ltxplugin://`, iframe ohne Rechte, CSP ohne Netzwerk, Nachrichten-Schnittstelle v1
- [x] Installieren mit Rechte-Bestätigung, Plugin-Verwaltung, Indikator im Chart, Panel als Modul
- [x] Zwei Beispiel-Plugins und `docs/PLUGINS.md`
- [x] `cargo check` und `pnpm tsc --noEmit`

## Phase 26: QA und Release

Ab hier sind Tests, Starten der App und Durchklicken erlaubt.

- [x] Unit-Tests: Stealth-Auslösung (Lücken, Wiederverbindung), Materialisieren, Notfall-Stop, Automationen nur enger, Slicing, Pair-Ausgleich, Screener-Fenster, Slippage, Korrelation und Beta, Telegram-Parser und Chat-ID, Plugin-Rechte
- [x] `cargo clippy`, `cargo test`, ESLint ohne Hinweise
- [ ] Testnet-Durchlauf jeder Funktion mit kleinen Größen, Ergebnis in `docs/QA.md`
- [ ] Ausfalltests: WLAN aus, App hart beenden, Mac schlafen legen
- [x] Gefundene Fehler beheben (Code-Reviews und Live-Prüfungen, siehe `docs/QA.md`)
- [x] Tag `v0.3.0`

Stand Phase 26 (13.12.2026): Unit-Tests, Clippy, ESLint, lesende Live-Prüfungen und drei Code-Reviews (Stealth und Schutz, Algo und Pair, Sicherheit) sind fertig, alle Funde behoben (siehe `docs/QA.md`). Offen sind nur Schritte, die den Besitzer brauchen: Testnet-Konto mit Guthaben, Touch ID, Telegram-Bot, WLAN aus, Ruhezustand. In der App ist nur ein Mainnet-Konto eingerichtet und Mainnet aktiv; LTX wurde deshalb nicht gestartet.

## Lizenz (Nachtrag 13.12.2026)

- [x] Offline-Lizenz im Core: Format, EIP-191-Prüfung gegen die Aussteller-Adresse, Ablage im Schlüsselbund, Prüfung alle 30 s
- [x] Pro-Commands, Order-Felder und Hintergrunddienste nur mit Lizenz; bei Ablauf Stealth-Stops an die Börse, Algos pausieren
- [x] Werkzeug `ltx-license` (keygen, issue, verify), Aussteller-Schlüssel im Schlüsselbund
- [x] Oberfläche: Einstellungen → Lizenz, Pro-Seiten und Pro-Bedienelemente mit Hinweis statt Funktion
- [x] Unit-Tests: Signatur, fremder Aussteller, manipulierte Felder, Ablauf, gesperrte Commands

## Notizen

Stand 11.12.2026, Beginn Phase 18.

- `docs/SPEC_EDGE.md` und `docs/PLAN_EDGE.md` gibt es nicht. Design-Grundlage sind die Tokens aus `docs/SPEC.md` Abschnitt 7.
- Doku geprüft am 11.12.2026: `trailingStop` ist als Exchange-Aktion dokumentiert (nur Perps). Ob `activationPx: null` mitgesendet oder weggelassen werden muss, sagt die Doku nicht; LTX sendet `null` wie in der Feldtabelle. Auf Testnet prüfen (Phase 26).
- HIP-4: Die Tick-/Lot-Seite nennt weiter keine Regeln für Outcomes. Outcome-Handel bleibt gesperrt, Phase 22 baut nur lesend.
- Stealth im REST-Modus (WS weg) liest Preise aus `metaAndAssetCtxs` je DEX (Gewicht 20), alle 3 s.
- Phase 21: Ob Börsen-Stops mit `positionTpsl` mitwachsen, wenn die Position größer wird, sagt die Doku nicht. TWAP, Iceberg und Pair setzen den Stop deshalb nach jedem Fill mit der neuen Positionsgröße neu und stornieren den alten. Auf Testnet prüfen (Phase 26).
- Phase 21: Bestes Gebot/Angebot für Slices kommt aus dem Live-Buch, sonst per `l2Book` (Gewicht 2). Hebel für den Carry-Stop-Vorschlag kommt aus `activeAssetData` (Gewicht 20, 60 s zwischengespeichert).
- Phase 21: Hoch/Tief der Verhältnis-Kerzen ist eine Näherung (Hoch A / Hoch B, Tief A / Tief B), Eröffnung und Schluss sind exakt.
- Phase 21: Carry ordnet einem Perp des Haupt-DEX das Spot-Paar gegen USDC mit gleichem Token-Namen zu und verlangt, dass dessen Mid höchstens 5 % vom Perp-Mark abweicht. `isCanonical` taugt nicht als Filter (nur PURR/USDC trägt es), und gleiche Namen gehören oft zu fremden Token (live: TRUMP, BERA, PUMP, MON auf Mainnet mit 60 bis 99 % Abweichung). Live am 11.12.2026: Mainnet PURR, HYPE, STABLE, AZTEC; Testnet nur PURR. Unit-Token wie UBTC oder UETH haben einen anderen Namen als der Perp und werden nicht zugeordnet, eine feste Namensliste baut LTX bewusst nicht ein.
- Phase 21: Vorhergesagtes Funding (`predictedFundings`, Eintrag `HlPerp`) wird durch `fundingIntervalHours` geteilt und so als Stundenrate geführt; live ist das Intervall überall 1.
- Phase 22: `hip3_sessions.json` liegt im App-Datenordner und wird beim ersten Start leer angelegt. LTX liefert keine Sitzungen, Zuordnungen oder Feiertage mit. Zeitzonen über `jiff` mit der Zeitzonen-Datenbank von macOS. Eine Lücke über 36 Stunden zwischen Schluss und nächster Öffnung gilt als Wochenend-Lücke.
- Phase 22: Die Fälligkeit eines Outcomes liest LTX aus dem ersten Datumsfeld der Beschreibung von Outcome oder Frage: `expiry`, `time`, `scheduledStart`, `scheduledDecision`, `dateTime`, `resolutionDeadline`, `decisionDeadline`, `deadline`, `listingDeadline` (Format `JJJJMMTT-HHMM`, UTC). Das Format ist nicht formal dokumentiert. Live geprüft am 11.12.2026: alle Felder in diesem Format, Fälligkeit bei 320 von 320 Mainnet- und 620 von 736 Testnet-Outcomes; der Rest hat nur Freitext und zeigt „ohne Angabe“.
- Phase 22: Für Outcomes liefert das Universum nur den Kontext der ersten Seite. Die Wahrscheinlichkeit der Gegenseite ist als 1 − Preis abgeleitet und mit ≈ markiert.
- Phase 22: Die Nachrichtensperre prüft nur Orders mit bekanntem Markt; Reduce-only bleibt immer erlaubt. Zeiten im CSV gelten als UTC, im ICS zählt `Z` oder `TZID`, sonst UTC.
- Phase 23: Ausführungsdaten entstehen ab jetzt beim Signieren (Order, Exit, Schließen, Umkehren, TP/SL). Ältere Fills und Orders aus anderen Oberflächen erscheinen im Bericht als „Extern“ ohne Slippage. Für Stops und Ziele ist die Referenz der Auslösepreis statt des Mids. Gebühren in einem Basis-Token (Spot-Kauf) rechnet LTX mit dem Fill-Preis in USD um.
- Phase 23: Korrelationen aus Log-Renditen von 1-h-Kerzen über 30 Tage, 30 Minuten zwischengespeichert. Vor einer neuen Order lädt der Core fehlende Kerzen höchstens 3 s lang; fehlt eine Korrelation, zählt die Position nicht mit und es kommt ein Hinweis.
- Phase 23: Der Steuer-Export nutzt `userFillsByTime`, `userFunding` und `userNonFundingLedgerUpdates`. Die API liefert höchstens 10 000 Fills; die Datei meldet das. Ablage in `~/Downloads/LTX`, vorhandene Dateien werden nicht überschrieben.
- Phase 24: Telegram-Doku geprüft am 11.12.2026 (Bot API: `getMe`, `getUpdates`, `sendMessage`). Der erste Abruf mit `offset: -1` verwirft liegengebliebene Befehle, Nachrichten älter als 2 Minuten werden ignoriert. Ohne Chat-ID lauscht der Bot trotzdem und zeigt den ersten fremden Chat zum Übernehmen an; Befehle und Alarme gibt es erst mit Chat-ID. Ausgang höchstens eine Nachricht je Sekunde, `retry_after` wird beachtet, lange Texte werden bei 4000 Zeichen geteilt. Ist am Bot ein Webhook gesetzt, liefert `getUpdates` nichts; LTX löscht keinen Webhook, der Fehler steht im Status.
- Phase 24: `/flat` pausiert laufende Algos und schließt dann jede Position über `close_position` (reduce-only, mit `risk::check`). `/cancel` nutzt dieselbe Prüfung wie die App, bei Stop-Pflicht bleibt der letzte Stop einer Position liegen. `/sperren` setzt eine Sperre der Art „fernbedienung“ bis Ende des Handelstags; wie alle Sperren läuft sie nur aus und lässt sich nicht vorzeitig aufheben.
- Phase 24: Touch ID über `LAContext` mit Richtlinie 2 (Geräteeigentümer, Passwort als Rückfall), gestartet im Core vor der Aktion. Mainnet-Grenze: Nominal aus der Order-Vorschau, bei Algos Limit- oder Mark-Preis mal Gesamtgröße, beim Pair die Nominalgröße. Reduce-only und Schließen sind ausgenommen, ebenso Stops, Automationen und `/flat`. Touch ID auch beim Ändern der Chat-ID und beim Einschalten der Fernbedienung.
- Phase 24: Die Oberfläche meldet Eingaben (Zeiger, Tasten, Scrollen) höchstens alle 15 s. Gesperrt lehnt der Command-Handler alles außer `app_lock_state`, `app_unlock` und `app_activity` ab. Ereignisse an die UI laufen weiter, der Sperrbildschirm verdeckt sie. Touch ID und App-Sperre auf echter Hardware in Phase 26 prüfen.
- Phase 25: Tauri behandelt eigene URI-Schemata wie `ltxplugin://` als lokalen Ursprung. Plugins kommen trotzdem nicht an Commands: Der Aufrufschlüssel von Tauri steckt nur in Skripten des Hauptframes, die Sandbox gibt einen undurchsichtigen Ursprung, `connect-src 'none'` sperrt `fetch` auf `ipc:`, und der Command-Handler lehnt Aufrufe mit Origin `null` oder `ltxplugin:` ab. In Phase 26 mit einem Test-Plugin prüfen.
- Phase 25: Ob WebKit `'self'` in einem Dokument mit undurchsichtigem Ursprung auf `ltxplugin://localhost` abbildet, ist nicht dokumentiert. Die Plugin-CSP erlaubt deshalb zusätzlich das Schema `ltxplugin:`. Ein Plugin könnte so statische Dateien eines anderen eingeschalteten Plugins laden, aber keine Daten, weil die nur per `postMessage` an das eigene Fenster gehen.
- Phase 25: Die CSP der App erlaubt Frames jetzt nur von `ltxplugin://localhost` (vorher `frame-src 'none'`). Die Plugin-CSP setzt `frame-ancestors` auf die App und `sandbox allow-scripts`, falls eine Datei außerhalb des iframes geöffnet wird.
- Phase 25: In API 1 zeichnen Indikator-Plugins nur im Preisbereich, Punkte und Marker müssen auf Kerzenzeiten liegen. Kerzen gibt es nur für `indicator`. Das Trade-Layout hat keine freien Modulplätze, Panels erscheinen deshalb als eigener Tab im unteren Bereich.
- Lizenz: Kein Lizenzserver (Netzwerkregel), Prüfung offline per Signatur, siehe `docs/DECISIONS.md` Nr. 17 und `docs/SPEC_PRO.md` Abschnitt 10. Eine Lizenz des Besitzers ist unbefristet ausgestellt und liegt nur lokal (`LTX-Pro-Lizenz.txt`, nicht im Repo).
- Review 13.12.2026: Ein Spot-Verkauf gilt für Sperren, Nachrichtensperre und Handelszeiten als Reduce-only, weil Spot auf Hyperliquid keine Short-Position eröffnen kann. Umkehren und das Vergrößern einer Order laufen jetzt durch die Risiko-Regeln und auf Mainnet über Touch ID. TP/SL an einer Position wird erst neu gesetzt und dann der alte storniert; Bracket-Ziele und andere Trigger bleiben stehen. Ob Hyperliquid eine zweite `positionTpsl`-Order gleicher Art annimmt oder die alte ersetzt, sagt die Doku nicht; LTX storniert die alte danach und ignoriert einen Fehler dabei. Auf Testnet prüfen.
- Review 13.12.2026: Antwortet die Börse auf einen Algo-Slice nicht (Netz, WebSocket, unlesbare Antwort), pausiert der Auftrag, zählt nach 6 s Fills derselben Seite aus den 20 s nach dem Senden nach und storniert einen liegenden Iceberg-Clip. Erst danach lässt er sich fortsetzen. Slices werden so bemessen, dass kein Rest unter 10 USD (mit 5 % Puffer) bleibt; ein solcher Rest beendet den Auftrag.
- Review 13.12.2026: Die App-Sperre steht in SQLite (`app_locked`) und gilt nach einem Neustart weiter.
- Umzug 13.12.2026: Die Pro-Erweiterung ist aus dem Entwicklungs-Repo `LTX` in dieses Repo (`ltx-desktop`, Stand 1.0.4) übernommen, Commit für Commit. Angepasst an 1.0.4: Mehrere TPs (`tps`) und der Order-Pfad mit Slices laufen zusammen, Algo-Slices setzen keine TPs. Beim Setzen von TP/SL an einer Position werden die alten TP-Stufen vorher storniert, Bracket-Ziele und Notfall-Stops eines Plans bleiben stehen. Mehrere TPs sind im Stealth-Modus und zusammen mit Bracket-Zielen gesperrt. Das Lizenz-Werkzeug ist wie `gen-types` ein Cargo-Beispiel. Seit 13.12.2026 sind die Pro-Oberfläche und die Meldungen des Cores auf Englisch übersetzt. Gespeicherte oder verglichene Werte (Order-Arten, Ausstiegsgründe, Telegram-Befehle, Plugin-Protokoll) bleiben bewusst deutsch und werden erst bei der Anzeige übersetzt.
