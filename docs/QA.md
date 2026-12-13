# QA-Bericht

Stand 29.11.2026, Testnet. Phase 9 ist teilweise erledigt; offene Punkte brauchen den Besitzer.

## Geprüft

| Bereich | Ergebnis |
|---|---|
| Signaturen | 12 Tests gegen die offiziellen Vektoren aus Python- und Rust-SDK: msgpack-Bytes, Action-Hash, `expiresAfter`, Vault, Phantom-Agent (Mainnet und Testnet), UsdSend, Withdraw, ApproveAgent, Prüfung der Wallet-Signatur. Alle grün. |
| `risk::check` | Ordergröße, Schließen über Limit, Hebel, Preisabweichung in beide Richtungen, Reduce-only ohne Position, falsche Richtung, zu groß, Spot und Outcome. Grün. |
| Rundung | 5 signifikante Stellen, Ganzzahlen, Dezimalgrenzen Perp/Spot, Größen, Draht-Format. Grün. |
| Orderbuch-Engine | Snapshot, Entfernen nach Index, Ersetzen nach Preis, Kumulierung, Gruppierung, Sweep. Grün. |
| Universum-Diff | Erster Abgleich ohne NEW-Meldung, neues Listing, verschwundener Markt als delistet, Cache übersteht Neustart. Grün. |
| Statische Prüfung | `cargo clippy --all-targets`, `cargo check`, ESLint, `tsc --noEmit`: keine Hinweise. |
| App-Start | Dev-Build und gebündelte Debug-App starten. Universum lädt (3126 Testnet-Märkte inkl. HIP-3, Spot, Outcomes), Kerzen landen im Cache, WebSocket verbindet in unter 1 s. Core-Log ohne Warnungen. |
| Reconnect | Ein serverseitiger Verbindungsabbruch wurde nach rund 1 s neu aufgebaut, Abos erneuert. |
| Seiten | Im gebündelten Debug-Build angesehen: Trade Perps und Spot, Markets, Portfolio, Orders, Funding, Transfer, Vaults, Alerts, Settings. Kontoansichten mit einer öffentlichen, aktiven Testnet-Adresse im Nur-Lesen-Modus geprüft (7 Positionen, rund 25 offene Orders): Positionen, Orders, Positions- und Orderlinien im Chart, Konto-Übersicht, Portfolio mit PnL-Verlauf und Gebührenstufe. Das Testkonto wurde danach wieder entfernt. |
| Sicherheit | Key-Material wird nur in `keys.rs` verarbeitet (Keychain). API-Wallet-Import liest den Key im Core aus der Zwischenablage und leert sie, der Key erreicht nie den WebView. Kein Log enthält Keys oder Signaturen. Der Core kennt nur die Hyperliquid-Hosts. CSP und Capabilities sind eng gesetzt. Mainnet ist im Core gesperrt (`MAINNET_UNLOCKED = false`), auch für Signaturen. |

## Gefunden und behoben

1. Endlosschleife beim Rendern: Zwei Zustand-Selektoren gaben bei jedem Aufruf ein neues Array zurück (`ProTools`, `TradesPanel`).
2. Nach einem Neuladen der Oberfläche sendete der Core weiter an tote Kanäle. Jetzt ersetzt jede neue UI-Sitzung die alten Kanäle und beendet alte Feeds.
3. Versionsabweichung zwischen `@tauri-apps/api` und der Rust-Crate.
4. Vite 8 minifiziert mit oxc; die Option `minify: "esbuild"` brach den Produktions-Build.
5. Clippy-Hinweise (Sortierung, Typ-Alias, ungenutzte Zuweisung).
6. Error-Boundary je Seite ergänzt, damit ein Komponentenfehler nicht die App lahmlegt.
7. Einstellungen stürzten ab: `freezePrototype` verträgt sich nicht mit der WalletConnect-Bibliothek. Option aus, WalletConnect wird erst bei Bedarf geladen.
8. Alle Märkte trugen nach dem ersten Start das NEW-Badge. Märkte aus dem ersten Abgleich gelten jetzt als Bestand (Basis-Zeitpunkt je Netz).
9. Liquidationspreise kamen ungerundet aus der API und werden jetzt auf gültige Preisstufen gerundet.

## Offen

- **Spot-Chart und aktive Navigation im verdeckten Fenster**: Bei Bedienung im Hintergrund zeichnete WKWebView den Spot-Chart nicht und die Hervorhebung der Navigation blieb stehen. Die Navigation ist im Browser nachweislich korrekt, die Spot-Kerzen kommen an. Bitte einmal im Vordergrund ansehen.
- **Testnet-Durchlauf mit echten Orders** (jeder Ordertyp senden, ändern, stornieren, Position mit TP/SL, Kill-Switch). Braucht ein Testnet-Konto mit Guthaben: API-Wallet (Modus B) oder WalletConnect mit Reown-Project-ID (Modus A). Das Testnet-Faucet setzt eine vorherige Mainnet-Einzahlung derselben Adresse voraus.
- **Reconnect-Test durch Netztrennung** am Rechner des Besitzers.
- **CSP zur Laufzeit** (Web-Inspector) bestätigen.
- **Vault-Transfer über WalletConnect**: Die Wallet muss Typed-Data mit Chain-ID 1337 signieren; manche Wallets lehnen das ab.
- **`cDeposit`/`cWithdraw`**: Typen stammen aus einem Community-SDK, auf Testnet verifizieren.
- **Chart nach langem Verbindungsabbruch**: Kerzen der Lücke werden erst beim nächsten Laden der Historie nachgeholt.

## Risiko-Engine und Journal (30.11.2026)

Geprüft mit Unit-Tests (`src-tauri/src/risk_tests.rs`, 23 neue Tests, insgesamt 45 grün), `cargo check`, `cargo clippy`, `pnpm tsc --noEmit`, ESLint:

- **Größenberechnung**: Risiko / Abstand Einstieg–Stop, abgerundet auf die Lot-Größe (Long und Short), Ablehnung bei Abstand 0 oder zu kleinem Risiko.
- **Jede Regel**: Stop-Pflicht (Order ohne Stop und TWAP abgelehnt, Spot ausgenommen), Stop auf falscher Seite, festes Risiko, Margin, Hebel, Tageslimit in R und USD inklusive offenem Risiko (Grenzfall genau am Limit erlaubt), Trades pro Tag (Aufstocken zählt nicht), Verlustserie mit Pause, Handelszeiten, Tilt (größer nach Verlust, Wiedereinstieg unter 60 s, Stop weiter weg, Pause setzt Sperre), Checkliste.
- **Sperrlogik**: Reduce-only geht immer, auch gesperrt; Sperre endet nur durch Zeitablauf; Tagessperre bis Beginn des nächsten Handelstags; Verlustserie sperrt für die Pausenzeit.
- **Änderungssperre**: Verschärfungen sofort, Lockerungen (auch gemischt) erst ab dem nächsten Handelstag mit Zeitstempel in SQLite; Werte ausgeschalteter Regeln frei änderbar; Checkliste erweitern sofort, kürzen später; Einheitenwechsel und Tagesbeginn gelten als Lockerung.
- **Journal**: Ein Trade aus zwei Fills (Long 1 @ 100, Stop 95, Schluss @ 95) ergibt −5,10 USD nach Gebühren und −1,02 R; danach löst ein Tageslimit von 1 R die Sperre aus, und nur Reduce-only geht durch. Auswertung: Trefferquote, Ø Gewinn/Verlust, Erwartungswert, Max. Drawdown, Kapitalkurve, 84 Heatmap-Zellen.
- **Oberfläche**: Seite „Risiko & Journal“ und Risiko-Wächter im Trade-Screen rendern (Sichtprüfung, ohne Konto).

Offen:

- **Testnet-Durchlauf mit echten Orders** (Order ohne Stop abgelehnt, Tageslimit sperrt, in der Sperre nur Reduce-only, geschlossener Trade mit korrektem R im Journal): nicht möglich, weil kein Testnet-Konto mit Guthaben verbunden ist. Die vier Abläufe sind auf Core-Ebene durch die Unit-Tests abgedeckt; die Börsenseite (Stop als TP/SL, Fills, Funding, Ausstiegsgrund über `orderStatus`) bleibt zu prüfen.
- `closedPnl` wird als Ergebnis ohne Gebühren behandelt (Netto = Σ closedPnl − Σ Gebühren + Funding). Mit dem ersten echten Trade gegen die Hyperliquid-Oberfläche abgleichen.
- Spot-Trades erfasst das Journal nicht (keine Stops an der Börse, kein Positions-Lebenszyklus); Risiko-Regeln gelten für Perps, für Spot nur Sperre und Handelszeiten.
- Die bestehenden Risikolimits (max. Ordergröße, Hebel, Preisabweichung) unterliegen nicht der Änderungssperre.


## Pro-Erweiterung v0.3.0, Phasen 18 bis 25 (11.12.2026)

### Automatisch geprüft

| Bereich | Ergebnis |
|---|---|
| Unit-Tests | 97 Tests grün (Stand 13.12.2026), dazu 5 lesende Live-Tests per `--ignored`. Für die Pro-Erweiterung: Stealth-Auslösung bei Kurslücken in beide Richtungen, Verbindungszustände (weg, noch weg, zurück), REST-Preisquelle mit Rückfall Mark/Mid, Materialisieren erst nach dem eingestellten Ausfall, Notfall-Stop (Faktor, Liquidationsabstand, grobe Stufen ab Einstand), Automationen nur enger inklusive Trailing, Einstand mit Gebührenpuffer, TWAP-Slices und Iceberg-Clips mit Lot-Rundung und Restmengen, Pair-Ausgleich mit Toleranz, Screener-Fenster 5 min / 1 h, OI-Änderung und Datenlücken, Slippage (positiv = schlechter), Korrelation und Beta, Telegram (Befehlswort, nur freigegebener Chat, alte Nachrichten, `/flat ok` binnen 60 s, Teilen langer Nachrichten), Plugin-Rechte (Manifest, unbekannte Rechte, Pfade, Ordner = ID, Standard aus, neue Rechte schalten ab, Auslieferung nur aus dem Plugin-Ordner, Installation nur bestätigt, keine Links, Änderung nach der Prüfung). Neu am 13.12.2026: Lizenz (Signatur des Ausstellers, fremder Aussteller, manipulierte Felder, Präfix, Ablauf, nur Pro-Commands gesperrt), alte REST-Preise, Slices ohne Rest unter Mindestwert, Handelszeiten über Mitternacht, ICS mit Erinnerungen und unbekannter Zeitzone, Outcome-Datum mit Nicht-ASCII. |
| Live-Tests, nur lesend | `live_universe_complete`, `live_arbitrum_rpc_read_only` und `bench_order_path` grün. Neu: `live_outcome_expiry_format` (Fälligkeit bei 320/320 Mainnet- und 620/736 Testnet-Outcomes, der Rest nur Freitext) und `live_carry_pairs` (Mainnet PURR, HYPE, STABLE, AZTEC; Testnet PURR). `predictedFundings` gegen `metaAndAssetCtxs` abgeglichen: Format wie erwartet, HlPerp-Intervall überall 1 h. |
| Statische Prüfung | `cargo clippy --all-targets`, `cargo check`, ESLint, `tsc --noEmit`: keine Hinweise. |

### Gefunden und behoben

1. Clippy: unnötiges `Ok(…?)` im Kalender, zwei komplexe Typen als Alias, Sortierung mit `sort_by_key`, verschachteltes `if` in der Vorschau.
2. ESLint: Carry- und Pair-Ticket lasen Werte außerhalb der Effekt-Abhängigkeiten. Die Angebote lesen jetzt Markt und Größe aus dem entprellten Schlüssel, die Vorbelegung von Markt und Stop nutzt Funktions-Updates.
3. Plugin-Frame: Effekt hing an einem nicht gelisteten Wert, jetzt über eine Referenz.
4. Outcome-Fälligkeit fehlte bei Fragen mit `resolutionDeadline`, `decisionDeadline` und ähnlichen Feldern (zum Beispiel alle Saison-Märkte). LTX liest jetzt alle Datumsfelder im Format `JJJJMMTT-HHMM`.
5. Carry fand wegen des Filters auf `isCanonical` nur PURR. Ohne den Filter hätte die reine Namensgleichheit fremde Token gepaart (TRUMP-Spot zu TRUMP-Perp mit 99,9 % Preisabstand). Jetzt gilt ein Spot-Paar nur bei höchstens 5 % Abstand zum Perp-Mark, geprüft in Liste, Angebot und Order-Pfad.
6. Vorhergesagtes Funding nahm eine feste Stunde an; jetzt aus `fundingIntervalHours` der API.

Code-Reviews am 13.12.2026 (Stealth und Schutz, Algo und Pair, Screener und Auswertung, Sicherheit), alle Funde behoben:

7. Stealth: REST-Preise eines früheren Ausfalls konnten einen Stop auslösen. Preise gelten jetzt höchstens 10 s, beim Abbruch der Verbindung werden sie verworfen.
8. Stealth: Lief das Materialisieren vor dem Ruhezustand ins Zeitlimit, blieb der Plan als „in Bearbeitung“ markiert und sein lokaler Stop feuerte nicht mehr. Der Merker gibt sich jetzt selbst frei.
9. Notfall-Stop direkt nach dem Fill: War die Position im Snapshot noch nicht sichtbar, konnte der Schutzwächter die neue Position schließen. LTX wartet jetzt bis 3 s auf die Position und überlässt sonst dem Schutzwächter das Nachsetzen.
10. Stealth-Exits bei WS-Ausfall scheiterten an der Preisabweichung zu einem bis zu 60 s alten Mark. Die REST-Abfrage frischt jetzt auch den Mark auf.
11. Umkehren und Vergrößern einer Order liefen an Sperren, Stop-Pflicht und Touch ID vorbei. Beides geht jetzt durch die Risiko-Regeln, auf Mainnet über Touch ID.
12. TP/SL an einer Position stornierte erst alle Trigger (auch Bracket-Ziele) und setzte dann neu. Jetzt erst neu setzen, dann nur die alten Positions-TP/SL stornieren, mit `risk::check`.
13. Doppelter Börsen-Stop, wenn ein Plan gerade aktiv wurde; doppelter Telegram-Alarm beim Notfall-Stop.
14. Algos: Kill-Switch und Lizenzende pausierten keine Algos; ein Slice konnte nach Pause, Abbruch oder Kontowechsel noch gesendet werden; ein nachträglich gelegter Clip blieb im Buch; ALO wiederholte jeden Fehler endlos; Reste unter 10 USD pausierten den Auftrag; ein Slice ohne Antwort wurde nicht gezählt; der Stop wuchs nach einem Abbruch nicht mehr mit.
15. Carry: Beim Abwickeln wurde mehr Spot verkauft als nach Gebühren vorhanden war, und ein Carry galt als geschlossen, obwohl der Spot noch gehalten wurde.
16. Auswertung: Beim seitenweisen Laden kamen Fills, Funding und Ledger doppelt in Steuer-Export und Monatsbericht. Fills, die vor der Börsenantwort eintrafen, blieben „Extern“. Der Steuer-Export warnt jetzt, wenn Fills außerhalb der letzten 10 000 liegen.
17. Kalender und Regeln: Unbekannte ICS-Zeitzonen wurden still als UTC gelesen, Titel aus Erinnerungen überschrieben den Termin, Handelszeiten über Mitternacht prüften den falschen Wochentag, der Tagesbeginn fiel bei der Zeitumstellung auf „jetzt“, und die Nachrichtensperre blockierte Spot-Verkäufe.
18. Sicherheit: Die App-Sperre war nach einem Neustart weg; Konto des anderen Netzes und Phantom-Agent ohne Touch ID; jeder fremde Telegram-Chat ersetzte das Übernahme-Angebot.
19. Oberfläche: Der Filter-Editor im Screener behielt beim Wechsel den alten Filter, Feiertage ließen sich nicht mit Komma eingeben. Outcome-Datumsfelder mit Umlauten hätten den Prozess beendet.

### Offen: braucht den Besitzer

Die App hat nur das Mainnet-Ledger-Konto, aktiv ist Mainnet. LTX wurde deshalb nicht selbst gestartet: Laufende Stealth-Pläne oder Automationen könnten dort echte Orders auslösen. Für den Durchlauf:

1. In den Einstellungen unter *Netzwerk* auf Testnet stellen (Wechsel auf Testnet braucht kein Touch ID).
2. Testnet-Konto anlegen: API-Wallet aus der Zwischenablage oder Ledger mit Agent. Testnet-USDC über das Faucet der Testnet-Oberfläche holen.
3. Alle Orders mit kleinen Größen (Mindestnotional), nur Testnet.

| Nr. | Funktion | Schritte | Erwartung | Ergebnis |
|---|---|---|---|---|
| 1 | Stealth-Stop | Long mit Stop-Modus Stealth, lokalen Stop knapp unter Mark | Nur Notfall-Stop im Buch, lokale Linie im Chart; bei Berührung reduce-only IOC, Journal-Eintrag, Alarm | offen |
| 2 | Notfall-Stop | Wie 1, Notfall-Stop im Buch prüfen | Abstand = Faktor × Stop-Abstand, Liquidationsabstand eingehalten | offen |
| 3 | Materialisieren per Knopf | Plan materialisieren | Stop und Ziel an der Börse, Notfall-Stop storniert | offen |
| 4 | Automationen | Einstand bei +x R, Teilverkauf, Zeit-Stop, Trailing nativ (Börse) und lokal (Stealth) | Stops nur enger, Protokoll je Auslösung. Prüfen, ob `trailingStop` mit `activationPx: null` angenommen wird | offen |
| 5 | Bracket | Ticket mit drei Zielen | Gegenstücke passen sich nach Teil-Fills an | offen |
| 6 | Screener | Filter mit Alarm anlegen | Treffer erscheinen, Alarm in der App und per Telegram | offen |
| 7 | TWAP / Iceberg | Kleiner TWAP (3 Slices), Iceberg mit sichtbarer Größe | Slices mit Streuung, Stop wächst mit; prüfen, ob `positionTpsl` mitwächst | offen |
| 8 | Pair / Carry | Pair mit Notional-Verhältnis, Carry auf Testnet nur mit PURR möglich | Beide Legs, Ausgleich bei Teil-Fill, Paar-PnL | offen |
| 9 | HIP-3-Zeiten, Kalender | Sitzung in `hip3_sessions.json` eintragen, Termin importieren, Nachrichtensperre auf blocken | Kennzeichen und Sperre greifen, Reduce-only bleibt erlaubt | offen |
| 10 | Outcomes | Seite Outcomes öffnen | Liste mit Fälligkeit (Format live geprüft), Positionen im Portfolio | offen |
| 11 | Auswertung | Monatsbericht, Portfolio-Risiko, Steuer-Export | Slippage je Fill, Korrelationen, CSV in `~/Downloads/LTX` | offen |
| 12 | Telegram | Bot bei @BotFather anlegen, Token übernehmen, Chat freigeben, Test senden, `/status`, `/positionen`, `/orders`, `/flat` + `/flat ok`, `/cancel`, `/sperren` | Antworten nur im freigegebenen Chat, `/flat` schließt reduce-only, Sperre bis Tagesende | offen |
| 13 | Touch ID | Risiko-Regel ändern, Telegram-Token setzen, Konto mit Agent löschen, Mainnet-Order über der Grenze (nur Vorschau bis zum Dialog, nicht senden) | Systemdialog erscheint, Abbruch verhindert die Aktion | offen |
| 14 | App-Sperre | Sperrzeit auf 1 min, warten | Sperrbildschirm; Commands abgelehnt; Entsperren mit Touch ID; Stops laufen weiter | offen |
| 15 | Plugins | `plugins/examples/sma-cross` und `book-imbalance` installieren und einschalten | Linien und Marker im Chart, Panel als Tab; Plugin-Konsole: `fetch` und `window.__TAURI_INTERNALS__` scheitern | offen |
| 16 | Lizenz | Einstellungen → Lizenz, Datei `LTX-Pro-Lizenz.txt` kopieren, „Aus Zwischenablage“; danach entfernen und wieder einsetzen | Status „Aktiv, unbefristet“; ohne Lizenz zeigen Pro-Seiten den Hinweis, Stealth-Stops kommen an die Börse, Algos pausieren | offen |

### Ausfalltests

| Test | Schritte | Erwartung | Ergebnis |
|---|---|---|---|
| WLAN aus | Mit offener Stealth-Position WLAN 60 s abschalten | Statusleiste „getrennt“, Alarm (auch Telegram, sobald wieder online), nach Rückkehr Preisprüfung; bei Ausfall über N s werden Stops materialisiert | offen |
| App hart beenden | `kill -9` während Stealth-Position | Notfall-Stop bleibt an der Börse; nach Neustart Abgleich der Pläne und Meldung | offen |
| Mac schlafen | Deckel zu mit Stealth-Position | Vor dem Ruhezustand materialisiert; mit „Wachhalten“ kein Ruhezustand bei offener Position | offen |
