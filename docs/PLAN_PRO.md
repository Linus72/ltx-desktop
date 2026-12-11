# LTX Pro: Bauplan (Phasen 18 bis 26)

Anforderungen: `docs/SPEC_PRO.md`. Regeln: `CLAUDE.md`. Punkte der Reihe nach abarbeiten, ein Commit pro abgehaktem Punkt (Conventional Commits, Autor ist der Besitzer). Gepusht wird erst nach der Abnahme durch den Besitzer, nicht nach jeder Phase.

In den Phasen 18 bis 25: keine Tests, keine Screenshots. Am Ende jeder Phase genau einmal `cargo check` und `pnpm tsc --noEmit`, nur deren Fehler beheben. Alle Tests kommen in Phase 26.

Offene Punkte aus `docs/PLAN.md` werden nicht angefasst, außer eine Aufgabe hier braucht einen davon; dann wird genau dieser Punkt vorgezogen und dort abgehakt. Gibt die Doku etwas nicht her: nicht drumherum bauen, unter „Notizen" eintragen, weitermachen.

## Phase 18: Stealth-Stops und Ausfallsicherheit

- [x] Typen und Einstellungen: Stop-Modus, Preisquelle, Positionsplan, Pro-Einstellungen
- [x] Positionspläne in SQLite, Abgleich nach Neustart, Meldung bei Positionen ohne Stop
- [ ] Risiko-Engine: Notfall-Stop in `risk::check` (Seite, Liquidationsabstand, Verlust in R), Stop-Pflicht als Notfall-Stop plus lokaler Stop, Vorschau
- [ ] Order-Pfad Stealth: Einstieg ohne Börsen-Stop, Notfall-Stop sofort nach Fill, Schutzwächter (nachsetzen, sonst schließen und Alarm)
- [ ] Stealth-Wächter: Mark/Mid/Last, reduce-only IOC mit Slippage-Grenze, lokales Ziel, REST-Preise bei WS-Ausfall, Preisprüfung nach Wiederverbindung
- [ ] Materialisieren: beim Beenden, vor dem Ruhezustand, nach WS-Ausfall über N s, per Knopf
- [ ] Wachhalten per IOKit Power Assertion
- [ ] Oberfläche: Stop-Modus im Order-Panel und in den Einstellungen, Chart-Linien lokal/Börse/Notfall, Statusleiste geschützt/ungeschützt, Alarm bei Verbindungsabbruch
- [ ] `cargo check` und `pnpm tsc --noEmit`

## Phase 19: Trade-Automationen

- [ ] Typen, Vorlagen in SQLite, zentrale Regel „nur enger"
- [ ] Einstand bei +x R, Teilverkäufe, Zeit-Stop
- [ ] Trailing: nativ (`trailingStop`) im Modus Börse, lokal im Modus Stealth und für Swing, Notfall-Stop in groben Stufen
- [ ] Bracket-Tickets mit bis zu drei Zielen, Gegenstücke anpassen oder löschen
- [ ] Protokoll und Journal-Einträge je Auslösung
- [ ] Oberfläche: Automationen im Order-Panel und in der Positionszeile
- [ ] `cargo check` und `pnpm tsc --noEmit`

## Phase 20: Screener

- [ ] Screener-Engine: Ringpuffer pro Markt, Fenster 5 min / 1 h / 24 h, OI-Änderung, Kerzen-Nachlader mit Gewichtsbudget
- [ ] Filter (fertig und eigene, speicherbar), Alarm pro Filter
- [ ] Änderungsstrom an die UI
- [ ] Seite „Screener" mit virtualisierter Tabelle, Klick öffnet den Markt
- [ ] `cargo check` und `pnpm tsc --noEmit`

## Phase 21: Lokales TWAP, Iceberg, Pair-Ticket

- [ ] Algo-Engine: lokales TWAP mit Streuung, Pausen und Prüfung gesamt und je Slice
- [ ] Iceberg
- [ ] Persistenz, nach Neustart fragen statt fortsetzen
- [ ] Pair-Ticket: Verhältnis (Notional oder Beta), Leg-Ausgleich, Verhältnis-Chart, Paar-PnL
- [ ] Carry-Ticket: Basis und Funding
- [ ] Oberfläche: Algo-Aufträge, Pair- und Carry-Ticket
- [ ] `cargo check` und `pnpm tsc --noEmit`

## Phase 22: Neue Märkte

- [ ] HIP-3-Handelszeiten: Konfigurationsdatei, Kennzeichen, Mark-Oracle-Abstand, Wochenend-Warnung
- [ ] Terminkalender mit ICS- und CSV-Import
- [ ] Risiko-Regel Nachrichtensperre (warnen oder blocken)
- [ ] Outcome-Märkte: Liste mit Fälligkeit, Positionen im Portfolio, Ticket nur lesend
- [ ] Oberfläche: Kalender, Kennzeichen, Zuordnung der Handelszeiten
- [ ] `cargo check` und `pnpm tsc --noEmit`

## Phase 23: Auswertung

- [ ] Ausführungsdaten beim Signieren, Auswertung je Fill
- [ ] Monatsübersicht nach Markt, Ordertyp und Tageszeit
- [ ] Portfolio-Risiko: Korrelationsmatrix, BTC-Beta, beta-gewichtetes Exposure
- [ ] Risiko-Regel korreliertes Gesamtrisiko
- [ ] Steuer-Export als CSV
- [ ] Oberfläche: Seite „Auswertung"
- [ ] `cargo check` und `pnpm tsc --noEmit`

## Phase 24: Fernbedienung und Sicherheit

- [ ] Telegram: Token im Schlüsselbund, Chat-ID, Long-Polling, Host freigeben
- [ ] Telegram-Befehle mit Bestätigung für `/flat`
- [ ] Alarme aufs Handy
- [ ] Touch ID für Mainnet-Orders über Grenze, Risiko-Limits, Netzwechsel, Schlüssel
- [ ] App-Sperre nach Inaktivität
- [ ] Oberfläche: Einstellungen „Fernbedienung" und „Sicherheit", Sperrbildschirm
- [ ] `cargo check` und `pnpm tsc --noEmit`

## Phase 25: Plugin-System (nur lesend)

- [ ] Manifest, Rechteprüfung, Plugin-Ordner, Standard aus
- [ ] Sandbox: URI-Schema `ltxplugin://`, iframe ohne Rechte, CSP ohne Netzwerk, Nachrichten-Schnittstelle v1
- [ ] Installieren mit Rechte-Bestätigung, Plugin-Verwaltung, Indikator im Chart, Panel als Modul
- [ ] Zwei Beispiel-Plugins und `docs/PLUGINS.md`
- [ ] `cargo check` und `pnpm tsc --noEmit`

## Phase 26: QA und Release

Ab hier sind Tests, Starten der App und Durchklicken erlaubt.

- [ ] Unit-Tests: Stealth-Auslösung (Lücken, Wiederverbindung), Materialisieren, Notfall-Stop, Automationen nur enger, Slicing, Pair-Ausgleich, Screener-Fenster, Slippage, Korrelation und Beta, Telegram-Parser und Chat-ID, Plugin-Rechte
- [ ] `cargo clippy`, `cargo test`, ESLint ohne Hinweise
- [ ] Testnet-Durchlauf jeder Funktion mit kleinen Größen, Ergebnis in `docs/QA.md`
- [ ] Ausfalltests: WLAN aus, App hart beenden, Mac schlafen legen
- [ ] Gefundene Fehler beheben
- [ ] Tag `v0.3.0`

## Notizen

Stand 11.12.2026, Beginn Phase 18.

- `docs/SPEC_EDGE.md` und `docs/PLAN_EDGE.md` gibt es nicht. Design-Grundlage sind die Tokens aus `docs/SPEC.md` Abschnitt 7.
- Doku geprüft am 11.12.2026: `trailingStop` ist als Exchange-Aktion dokumentiert (nur Perps). Ob `activationPx: null` mitgesendet oder weggelassen werden muss, sagt die Doku nicht; LTX sendet `null` wie in der Feldtabelle. Auf Testnet prüfen (Phase 26).
- HIP-4: Die Tick-/Lot-Seite nennt weiter keine Regeln für Outcomes. Outcome-Handel bleibt gesperrt, Phase 22 baut nur lesend.
