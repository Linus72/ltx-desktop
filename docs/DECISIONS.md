# Entscheidungen

## 1. Hyperliquid-Client: eigener Client statt SDK (29.11.2026)

Geprüft wurden die veröffentlichten Quellen von `hyperliquid_rust_sdk` 0.6.0 (offiziell) und `hypersdk` 0.3.2 (Community). Gelesen und durchsucht, nicht gebaut. Aktivität per GitHub-API.

| Kriterium | hyperliquid_rust_sdk 0.6.0 | hypersdk 0.3.2 |
|---|---|---|
| HIP-3 (`dex`-Parameter, Builder-Asset-IDs) | nein, `meta` ohne `dex` | ja |
| Aktuelle WS-Abos (`l2`, `bbo`, `fastAssetCtxs`, `pac`, `sac`, `webData3` …) | nur alter Satz (`allMids`, `l2Book`, `webData2` …) | fast alle, aber **kein `pac`/`sac`**, geschlossenes Enum, unbekannte Frames werden verworfen |
| L1-/Agent-Signatur | ohne `expiresAfter`, ethers 2 | vollständig, alloy |
| Nutzersignierte EIP-712-Aktionen | lückenhaft, nur mit lokalem Key, keine Typed-Data ohne Key | vollständig, Typed-Data ohne Key möglich; 0.3.2 signiert `withdraw3` mit falschem Typnamen (Fix nur auf main) |
| Zahlentypen | `f64` für Preis und Größe | `rust_decimal` |
| Pflege, Abhängigkeiten | letztes Release 05/2025, ethers (veraltet), native-tls, eigene WS-Tasks | aktiv (Release 24.11.2026), ein Maintainer, alloy 2, eigener WS-Stack (`yawc`), anyhow |
| Nur Signatur-Bausteine nutzbar | nein, alles `pub(crate)` | ja, zieht aber alloy 2 und anyhow mit |

**Entscheidung:** eigener schlanker Client hinter dem `Exchange`-Trait: reqwest (rustls), tokio-tungstenite, alloy `sol!`-Strukturen für EIP-712, rmp-serde für den Action-Hash. Kein SDK als Abhängigkeit.

**Begründung:**

- Das offizielle SDK scheidet aus: `f64` für Preise, kein HIP-3, kein `expiresAfter`, nur alte Abos, keine Pflege seit 18 Monaten.
- hypersdk liegt inhaltlich nah, widerspricht aber den Projektregeln: fremder WS-Stack und Reconnect-Logik außerhalb unserer Kontrolle, fehlende Abos `pac`/`sac`, geschlossenes Abo-Enum, bekannter Signaturfehler im aktuellen Release. Hinter dem `Exchange`-Trait wäre es ein fremder Core.
- Der Signatur-Teil ist klein (etwa 300 Zeilen) und wird nach offizieller Doku und dem Python-SDK umgesetzt:
  1. Action-Hash: `keccak256(msgpack(action) ‖ nonce u64 BE ‖ 0x00 | 0x01+vault ‖ [0x00 + expiresAfter u64 BE])`.
  2. Phantom-Agent `{source: "a" Mainnet | "b" Testnet, connectionId}`, Domain `Exchange` / `1` / chainId 1337 / Nulladresse.
  3. Nutzersignierte Aktionen: Primärtyp `HyperliquidTransaction:<Name>`, Domain `HyperliquidSignTransaction` / `1` / chainId = `signatureChainId`.
  4. Für WalletConnect wird die Typed-Data als JSON erzeugt und an die Wallet gegeben, die Signatur wird angehängt. Der Haupt-Key bleibt in der Wallet.
- Geprüft wird in Phase 9 gegen die Testvektoren des Python-SDK.

## 2. Typgenerierung: ts-rs

Typen werden in Rust mit `#[derive(TS)]` definiert und per `pnpm gen:types` (Cargo-Beispiel `gen-types`) nach `src/bindings/` exportiert. Kein Testlauf nötig. Tauri-Commands werden in `src/lib/ipc.ts` dünn typisiert, die Datentypen kommen ausschließlich aus den Bindings.

## 3. WalletConnect im Frontend

Die WalletConnect-Sitzung läuft im WebView (Sign-Client), weil es keinen ausgereiften Rust-Client gibt. Das Frontend reicht nur die vom Core erzeugte Typed-Data an die Wallet weiter und gibt die Signatur an den Core zurück. Private Keys berührt das Frontend nie: Der Haupt-Key liegt in der Wallet, Agent-Keys nur im Core und in der Keychain. CSP erlaubt dafür ausschließlich das WalletConnect-Relay.

## 4. Einzahlung über die Arbitrum-Bridge statt CCTP (29.11.2026)

Die Hyperliquid-Doku empfiehlt inzwischen CCTP. Dafür bräuchte LTX aber die Circle-API (`iris-api.circle.com`) für die Gebühren, und die liegt außerhalb der erlaubten Hosts. Die bisherige Arbitrum-Bridge wird laut Doku weiter verarbeitet und entspricht der SPEC („USDC über die Arbitrum-Bridge"). LTX baut dafür nur einen ERC-20-Transfer an die Bridge-Adresse, die Wallet sendet ihn per WalletConnect. Mindestbetrag 5 USDC wird im Core erzwungen.

## 5. Vault-Transfers über die Wallet signieren (29.11.2026)

`vaultTransfer` ist eine L1-Aktion, die laut Doku nur das Hauptkonto ausführen soll. Im Modus A signiert deshalb die Wallet den Phantom-Agent (Domain „Exchange", Chain-ID 1337). Manche Wallets lehnen Typed-Data mit fremder Chain-ID ab; das wird in Phase 9 geprüft. Die Vault-Liste kommt aus `vaultSummaries`, den eigenen Beteiligungen (`userVaultEquities`) und manuell hinzugefügten Adressen, weil die Statistik-Hosts der offiziellen Oberfläche nicht erlaubt sind.

## 6. Mehrere Designs statt „nur Dark Mode" (29.11.2026)

Auf Wunsch des Besitzers bietet LTX fünf Designs (LTX, Nacht, Graphit, OLED, Hell), zwei Dichten (Kompakt mit 22-px-Zeilen, Komfortabel mit 28 px) und die Farbkonvention „Rot steigt". Das Design „LTX" entspricht exakt den Tokens aus SPEC Abschnitt 7 und bleibt Standard. Technisch sind alle Tokens CSS-Variablen, die zur Laufzeit gesetzt werden; der Chart färbt sich mit.

## 7. Phantom über eine Loopback-Brücke (29.11.2026)

Phantom spricht kein WalletConnect, sein Deeplink-Protokoll kann nur Solana, und Arbitrum unterstützt Phantom nicht. Die Erweiterung injiziert aber `window.phantom.ethereum` auf `127.0.0.1`. LTX startet deshalb für jede Signatur einen kurzlebigen HTTP-Dienst nur auf `127.0.0.1:47821`, öffnet die Seite in Chrome und lässt Phantom die im Core gebaute Typed-Data signieren (`eth_signTypedData_v4`, Domain-chainId = aktive Kette der Wallet). Absicherung: Einmal-Token im URL-Fragment, Host- und Origin-Prüfung, strenge CSP, 5 Minuten Zeitlimit, Signatur wird im Core gegen die Wallet-Adresse geprüft. Es kommt kein externer Host hinzu. Einzahlungen über die Arbitrum-Bridge gehen mit Phantom nicht.

## 8. Orders über den WebSocket, HTTPS als Rückfall (29.11.2026)

L1-Aktionen (Orders, Stornos, Änderungen, Hebel) gehen als `post` mit Typ `action` über die ohnehin offene WebSocket-Verbindung. Das spart pro Order den HTTPS-Aufbau und den Request-Overhead. Steht die Verbindung nicht oder kommt nach 4 s keine Antwort, sendet der Core denselben, identisch signierten Body per HTTPS. Doppelt ausgeführt werden kann nichts, weil Hyperliquid jede Nonce nur einmal annimmt; meldet die Börse beim Rückfall eine bereits benutzte Nonce, zeigt LTX „Status unklar" statt eines Fehlers. Wallet-signierte Aktionen (Transfers, Auszahlungen) bleiben bei HTTPS. Jede Order misst Core-Zeit (Eingang bis Versand), Börsenzeit und Transport; die UI zeigt das in Statusleiste, Toast und den Netzwerk-Einstellungen.

## 9. Marktdaten mit 60 fps (29.11.2026)

SPEC sah höchstens alle 33 ms ein Paket pro Kanal vor. Auf Wunsch des Besitzers (möglichst schnelles Terminal) bündelt der Core jetzt standardmäßig alle 16,7 ms (60 fps); in den Einstellungen unter Handel lässt sich auf 30 fps zurückstellen, um Akku zu sparen. Die Änderung wirkt sofort auf laufende Feeds.

## 10. Mainnet-Schalter vor Abschluss von Phase 9 (29.11.2026)

Auf ausdrücklichen Wunsch des Besitzers ist der Mainnet-Schalter (Phase 10) schon jetzt verfügbar, obwohl der Testnet-Durchlauf aus Phase 9 mangels Testnet-Guthaben offen ist. Aus der Konstante `MAINNET_UNLOCKED` wurde ein Laufzeit-Schalter: Er liegt in den Einstellungen (`mainnetUnlocked`, Standard aus), lässt sich nur über den eigenen Befehl `set_mainnet_unlocked` ändern (nicht über das normale Speichern) und verlangt im Dialog einen Haken plus die Eingabe `MAINNET`. Sperren schaltet ein aktives Mainnet sofort auf Testnet zurück. Alle bisherigen Sperrstellen (Order-Versand, Wallet-Aktionen, Einzahlung, Start) prüfen den Schalter. Echte Orders auf Mainnet sendet nur der Besitzer selbst, nie Claude.

## 11. Neue Listings sofort erkennen (29.11.2026)

Zusätzlich zum Abgleich alle 60 s prüft der Core jeden Kontext aus dem Live-Strom (`pac`, `sac`): Taucht ein Perp-Index oder Spot-Coin auf, den das Universum nicht kennt, gleicht er das Universum sofort ab (höchstens alle 10 s). Bleibt ein Coin danach unbekannt, wird er ignoriert, damit kein Dauerabruf entsteht. Fehlt eine DEX in `allPerpMetas`, lädt der Core ihre `meta` einzeln nach. Ein Lesetest (`live_universe_complete`) zählt gegen die API: Mainnet 11 DEXs, 574/574 Perps, 359/359 Spot, 301 Outcomes; Testnet 289 DEXs, 1054/1054 Perps, 1348/1348 Spot.

## 12. Ledger direkt per USB (30.11.2026)

Auf Wunsch des Besitzers verbindet LTX einen Ledger ohne Ledger Wallet und ohne WalletConnect. Der Core nutzt `alloy-signer-ledger` (USB-HID über `coins-ledger`), Pfad `m/44'/60'/{n}'/0/0` wie Ledger Live. Ablauf: Adresse am Gerät anzeigen und bestätigen (`GET_PUBLIC_KEY`, P1 = 1), dann `approveAgent` signieren. Hyperliquids EIP-712-Daten signiert die Ethereum-App im Hash-Modus (`SIGN_ETH_EIP_712`), dafür muss „Blind signing" an sein. Der Core verifiziert jede Signatur gegen den eigenen Digest (Test: alloy-`TypedData`-Hash = Core-Digest). Wallet-Aktionen (Auszahlung, Transfers, Staking, Vault) signiert ebenfalls der Ledger; der zugehörige Kontoindex liegt in SQLite (`ledger_index:{adresse}`, kein Geheimnis). Einzahlungen siehe Nr. 13.

## 13. Ledger-Einzahlung über den offiziellen Arbitrum-RPC (30.11.2026)

Der Besitzer hat Arbitrum als zusätzlichen Host freigegeben (CLAUDE.md, Netzwerkregel). Nur der Rust-Core spricht `https://arb1.arbitrum.io/rpc` (42161) und `https://sepolia-rollup.arbitrum.io/rpc` (421614) an, beide laut docs.arbitrum.io; die WebView-CSP bleibt unverändert. Ablauf: Chain-ID prüfen, USDC- und ETH-Guthaben prüfen, Gas schätzen (+20 %), EIP-1559-Transaktion `transfer(bridge, betrag)` an den USDC-Vertrag bauen, am Ledger signieren, Signatur gegen die Ledger-Adresse prüfen, `eth_sendRawTransaction`, bis 60 s auf die Quittung warten. Mindestbetrag 5 USDC wie bisher. Gutgeschrieben wird der Absender, also die Ledger-Adresse. Lesetest `live_arbitrum_rpc_read_only`: Chain 42161, Gas-Schätzung rund 41.000.

## 14. Risiko-Engine und Journal (30.11.2026)

Alle Regeln laufen in `trading::guard` vor der Signatur (in `place`, `modify`, `set_position_tpsl` und beim Stornieren über die UI); die reine Logik steht testbar in `trading::rules`. Regeln und vorgemerkte Lockerungen liegen in SQLite (`risk_rules`), Sperren je Netz und Konto (`risk_lock:…`), es gibt keinen Befehl zum Aufheben. Ab Werk ist nur die Stop-Pflicht an; Einschalten wirkt sofort, Ausschalten erst am nächsten Handelstag. Das Tageslimit in R rechnet mit 1 R = Risiko pro Trade aus den Regeln; das R eines Trades im Journal ist das beim Einstieg eingestellte Risiko. Das Journal bildet Trades aus `startPosition` der Fills, speichert Kerzen-Schnappschüsse als Daten (die UI zeichnet Einstieg, Stop, Ziel, Ausstieg) und legt am Ende jedes Handelstags einen Sitzungsbericht in SQLite ab; Exporte landen in `~/Downloads/LTX`. Heatmap in 2-Stunden-Blöcken, damit jede Zelle lesbar bleibt. `docs/SPEC_EDGE.md`, `docs/PLAN_EDGE.md` und eine Design-Vorlage existierten nicht.

## 15. Vier Designs mit eigener Form (08.12.2026)

Auf Wunsch des Besitzers kann ein Design mehr als Farben setzen: Schrift, Schriftgrößen, Radien, Abstand zwischen den Panels und eine Oberfläche (`flat`, `cards`, `glass`). Neu sind **Glas** (schwarzes Liquid Glass) und **Glas Hell** mit der macOS-Systemschrift SF Pro, schwebenden, halbtransparenten Panels über einem dezenten Farbschimmer, Lichtkante und Milchglas-Unschärfe für Menüs, Dialoge und Tabellenköpfe, sowie **Broker** im Stil einer Neobroker-App: Schwarz-Weiß, runde Karten ohne Rahmenlinien, größere Zahlen, Pillen-Buttons und Inter mit einstöckigem „a" und offenen Ziffern. Der Besitzer nannte zwei Designs, Glas Hell ist die dritte, hell gespiegelte Variante. Auf Wunsch kam **Bernstein** dazu: ein klassisches Terminal mit Bernstein-Akzent auf warmem Schwarz, eckigen Kanten und durchgehend SF Mono (ebenfalls Systemschrift); Ziffern bleiben dabei so breit wie bei Inter, die Layouts passen also weiter. Es werden keine Schriftdateien, Logos, Texte oder Markennamen einer Bank oder Börse übernommen; SF Pro kommt vom System und wird nicht gebündelt. Unschärfe sitzt nur auf schwebenden Elementen, nie auf den Panels selbst, damit 60-fps-Daten nicht ständig neu weichgezeichnet werden. Wer schon eingerichtet hat, bekommt die neuen Designs einmalig beim nächsten Start in einem Auswahldialog angeboten. LTX bleibt Standard und entspricht weiter exakt SPEC Abschnitt 7.

## 16. Glas als Standard-Design (09.12.2026)

Auf Wunsch des Besitzers startet LTX bei einer Neuinstallation im Design **Glas** (schwarzes Liquid Glass mit SF Pro) statt in LTX. Wer schon ein Design gewählt hat, behält es. Die Tokens aus SPEC Abschnitt 7 gelten weiter für das Design LTX. Die Einrichtung setzt jetzt zuerst das Flag für den Design-Dialog und erst danach `onboarded`, damit „Neue Designs“ nicht direkt nach der Einrichtung erscheint. App-Icon und Logo-Dateien in `assets/` sind passend dazu weiß mit schwarzem Zeichen; das Icon hat eine feine Kante und einen leichten Schatten, damit es auf hellem Grund nicht verschwindet. Das Dock-Icon folgt weiter der Akzentfarbe des aktiven Designs, im Design LTX also Lime.

## 17. Offline-Lizenz für LTX Pro (13.12.2026, aufgehoben durch Nr. 18)

Auf Wunsch des Besitzers laufen die Pro-Erweiterungen nur mit Lizenz. Ein Lizenzserver scheidet aus, weil die Netzwerkregel keinen weiteren Host erlaubt. Deshalb signiert ein Aussteller-Schlüssel (secp256k1, EIP-191 wie bei Ethereum-Nachrichten, über das schon vorhandene alloy) ein kleines JSON; die App kennt nur die öffentliche Adresse und prüft offline. Der Aussteller-Schlüssel liegt im Schlüsselbund des Besitzers, nie im Repo; ausgestellte Lizenzdateien sind per `.gitignore` ausgeschlossen. Schutzfunktionen sind nie hinter der Lizenz: Läuft sie ab, kommen Stealth-Stops an die Börse und Algos pausieren, statt Positionen ungeschützt zu lassen. Eine Offline-Lizenz lässt sich nicht widerrufen; wer den Code ändert, kann die Prüfung entfernen. Für ein privates Terminal ist das ausreichend.

## 18. Pro frei für alle (14.12.2026)

Auf Wunsch des Besitzers ist das Repo öffentlich und die Pro-Erweiterung für alle frei. Lizenzprüfung, Lizenz-Werkzeug `ltx-license`, die Einstellungsseite „Lizenz“ und die Pro-Hinweise in der Oberfläche sind entfernt. Nr. 17 gilt nicht mehr.
