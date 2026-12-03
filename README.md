<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo/ltx-logo-dark.svg">
  <img src="assets/logo/ltx-logo-light.svg" alt="LTX" height="72">
</picture>

### Local Trading Exchange

**Local-first trading terminal for Hyperliquid.**<br>
Native macOS app with a Rust core. Non-custodial, no server.

[![Platform](https://img.shields.io/badge/macOS-12%2B-111?logo=apple&logoColor=white)](#install)
[![Rust core](https://img.shields.io/badge/core-Rust-B7410E?logo=rust&logoColor=white)](#architecture)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)
[![License](https://img.shields.io/badge/license-Apache--2.0-C8FF2E)](LICENSE)
[![Status](https://img.shields.io/badge/status-beta-orange)](#status)

[Install](#install) · [Features](#features) · [Security](#security-model) · [Architecture](#architecture) · [Build from source](#build-from-source) · [FAQ](#faq)

</div>

> [!WARNING]
> LTX is beta software. Trading perpetuals with leverage can cost you all of the money you put in, and bugs can make it worse. Use it at your own risk, start on Testnet and only trade amounts you can afford to lose. See the [disclaimer](#disclaimer).

<br>

![LTX trading screen: chart, order book, trades, order panel with risk sizing and the risk guard](.github/assets/trade.png)

## Why LTX

Most trading front ends are websites. Your keys live in a browser extension, every click travels through someone else's server, and your strategy is one tab away from a phishing page. LTX takes the opposite route:

- **Your Mac is the exchange terminal.** LTX talks directly to the Hyperliquid API. There is no LTX server, no account, no telemetry and no fee on top of the exchange.
- **Keys never touch the UI.** Signing happens in a Rust process. Keys live in the macOS Keychain and nowhere else: not in the web view, not in logs, not in the database.
- **Discipline is built in.** A risk engine checks every order *before* it is signed: position size from fixed risk, mandatory stop-loss, daily loss limit, loss-streak pause and tilt detection. A trading journal records every trade automatically, in USD and in R.
- **Built for speed.** The order path (preview, risk check and signature) takes about **53 µs** in the core. Orders go out over the already open WebSocket, and market data reaches the screen at 60 fps.

## Features

### Trading
- **Order types:** Limit (GTC, IOC, post-only), Market with slippage cap, Stop and Take-Profit (market or limit), Scale orders, TWAP
- **TP/SL attached to the entry** and placed on the exchange, reduce-only, one-click mode or confirmation dialog
- **Position tools:** modify, cancel, cancel all, close (full or partial), reverse, position TP/SL with up to five partial take profits, leverage and cross/isolated margin
- **Kill switch** (cancel everything and flatten) and **dead-man switch** (scheduled cancel on disconnect)
- **Every market Hyperliquid lists:** all perps across all perp DEXs (including HIP-3 markets such as stocks, indices and commodities), all spot pairs and HIP-4 outcomes (read-only). New listings appear within seconds.
- **Live latency readout** for each order: core time, exchange round trip and transport

### Market data
- Candlestick charts from 1m to 1M with MA, EMA, Bollinger Bands, VWAP, RSI and MACD, drawing tools and a log scale
- Order book with price grouping and depth bars, a trades tape with size filter and cumulative volume delta (CVD)
- Mark and oracle prices, 24h stats, open interest, funding with countdown, and a funding page that compares venues
- Markets overview with gainers, losers, new listings, categories, favorites and a command palette (⌘K)

### Risk engine
Enforced in the Rust core before any signature. The UI only displays state.

| Rule | What it does |
|---|---|
| Fixed risk per trade | Size = risk ÷ distance from entry to stop, rounded down to the lot size. Rejected if margin or leverage limits do not allow it. |
| Mandatory stop-loss | No stop, no signature. The stop is placed on the exchange as TP/SL, and the last stop of an open position cannot be cancelled. |
| Daily loss limit | In R or USD, counting realized loss plus open risk. When it is hit, trading is locked until the next trading day. Only reduce-only orders pass. |
| Trades per day | Caps new trades per trading day. |
| Loss-streak pause | Locks trading for a set time after N consecutive losses. |
| Max leverage | Rejects orders above your leverage rule. |
| Trading hours | Allows new positions only in your time window and on chosen weekdays. |
| Tilt detection | Flags a bigger position right after a loss, re-entry within 60 s of a stop, or a stop moved further away. Can pause trading as well. |
| Pre-trade checklist | Your own checklist. The order buttons unlock only after you tick it, and it resets after every trade. |

**Change lock:** tightening a rule takes effect immediately, while loosening one waits until the next trading day (timestamped in SQLite). There is no unlock button.

### Trading journal
- Every perp trade is captured automatically from your fills: market, side, size, entry and exit, result in **USD and R**, fees, funding, duration, max adverse and favorable excursion, exit reason, setup tag and notes
- **Chart snapshot** at entry and exit with lines for entry, stop, target and exit
- **Analytics** for today, 7 days, 30 days or all time: win rate, average win and loss in R, expectancy, max drawdown, an equity curve in R, an expectancy heatmap by weekday and time of day, and a breakdown by setup. Every view states how many trades it is based on.
- **Export** to CSV and Markdown, plus an automatic session report at the end of each trading day

### Wallets
| Option | How it works | Trading | Deposits and withdrawals |
|---|---|---|---|
| **Ledger (USB)** | LTX talks to the Ledger directly. You confirm the address on the device, then approve the local agent key once. | ✓ | ✓ Deposit via the Arbitrum bridge straight from LTX, signed on the Ledger |
| **Phantom** | A local page on `127.0.0.1` lets the Phantom extension approve the agent key once | ✓ | Withdrawals and transfers ✓, deposits elsewhere (Phantom does not support Arbitrum) |
| **WalletConnect** | Any WalletConnect wallet (MetaMask Mobile, Rabby, Ledger Live and others), using your own Reown project ID | ✓ | ✓ |
| **API wallet** | Import an API wallet created on Hyperliquid. The key goes from the clipboard straight into the Keychain. | ✓ | – |
| **Watch-only** | Follow any address | – | – |

Also included: sub-accounts, spot ⇄ perp transfers, withdrawals, vaults and HYPE staking.

### Make it yours
- Five themes (LTX, Night, Graphite, OLED, Light), any accent color (it recolors the logo and the Dock icon too), compact or comfortable density, and red-up/green-down if that is your convention
- Layout presets (Standard, Pro, Scalper, Compact, Chart focus) with resizable panels and the order panel on either side
- Remappable hotkeys, price alerts, sounds and macOS notifications for fills and new listings
- First-run onboarding and a guided tour
- **English and German.** LTX follows your macOS language, and you can switch it any time under *Settings → Appearance*.

<table>
  <tr>
    <td><img src=".github/assets/markets.png" alt="Markets overview"></td>
    <td><img src=".github/assets/rules.png" alt="Risk rules"></td>
    <td><img src=".github/assets/design.png" alt="Themes and accent color"></td>
  </tr>
  <tr>
    <td align="center"><sub>All markets, live</sub></td>
    <td align="center"><sub>Risk rules with change lock</sub></td>
    <td align="center"><sub>Themes and accent colors</sub></td>
  </tr>
</table>

## Install

1. Download `LTX_<version>_universal.dmg` from [Releases](../../releases). It runs natively on Apple Silicon and Intel, macOS 12 or later.
2. Open the DMG and drag **LTX** into **Applications**.
3. Launch LTX. Builds are signed with an Apple Developer ID and notarized by Apple, so macOS opens them without warnings.

In the onboarding you choose **Testnet** (practice money) or **Mainnet** (real money). Mainnet only activates after an explicit confirmation and can be locked again with one click (see [Security model](#security-model)).

### Updates
LTX keeps itself up to date. At launch and every six hours it checks [Releases](../../releases) for a newer version, verifies the update against the signing key built into the app, installs it in the background and shows **Restart** in the status bar. Nothing restarts on its own, and open orders and positions stay on the exchange. You can turn automatic updates off or check manually under *Settings → About LTX*.

### First steps
1. Follow the onboarding: pick a theme, a layout and the network, then connect a wallet.
2. Fund the account. Hyperliquid requires at least **5 USDC** per deposit; anything less is lost.
3. Set your risk rules under *Settings → Risk rules*. Turning rules on is instant.
4. New to LTX? Trade on Testnet first. You can switch networks any time under *Settings → Network*.

## Security model

- **Agent keys.** Your main wallet (Ledger, Phantom, WalletConnect) signs one `approveAgent` action. After that, a local agent key signs orders. That key can trade, but it **cannot withdraw**. Withdrawals and transfers are signed by your main wallet every time.
- **Keys only in Rust and the Keychain.** Never in the web view, in logs, in SQLite or in the repository.
- **Signatures are verified before sending.** Every wallet or Ledger signature is checked against the digest the core computed itself.
- **A risk check before every signature,** with no exceptions for one-click or hotkeys.
- **Exact decimals.** Prices and sizes use `rust_decimal`, never floating point. They cross the UI boundary as strings.
- **A short network allowlist.** The core only talks to `api.hyperliquid.xyz` and `api.hyperliquid-testnet.xyz` (HTTPS and WSS). Optional extras: the WalletConnect relay when that mode is used, the official Arbitrum RPCs `arb1.arbitrum.io` and `sepolia-rollup.arbitrum.io` for Ledger deposits, `127.0.0.1` for the Phantom bridge, and GitHub Releases (`github.com` and its download host) for signed updates, which you can switch off. The web view runs under a strict Content Security Policy.
- **Mainnet only on purpose.** LTX starts on Testnet. Mainnet takes an explicit confirmation, in the onboarding or under *Settings → Network*, and locking it again switches back immediately.

Found a vulnerability? See [SECURITY.md](SECURITY.md).

## Architecture

```mermaid
flowchart LR
    subgraph Mac["Your Mac"]
        UI["React UI<br/>(WebView)"]
        subgraph Core["Rust core"]
            WS["WebSocket manager<br/>order book engine"]
            RISK["Risk engine"]
            SIGN["Signing<br/>(alloy, EIP-712)"]
            JOURNAL["Journal and analytics"]
            DB[("SQLite")]
            KC[("macOS Keychain")]
        end
        LEDGER["Ledger (USB)"]
    end
    HL["Hyperliquid API<br/>HTTPS and WSS"]
    ARB["Arbitrum RPC<br/>(Ledger deposits)"]

    UI <-- "typed commands and channels" --> Core
    WS <--> HL
    RISK --> SIGN --> WS
    SIGN <--> KC
    SIGN <--> LEDGER
    JOURNAL --> DB
    Core --> ARB
```

- **Core (Rust):** tokio, tokio-tungstenite and reqwest over rustls, alloy for EIP-712 and L1 signing, `rust_decimal`, `rusqlite`, `keyring` and `alloy-signer-ledger`. Everything time-critical and everything that touches money lives here: WebSocket, order books, signing, order routing, risk, persistence.
- **UI:** React, TypeScript (strict), Vite, Tailwind CSS v4, Zustand and TradingView Lightweight Charts. The UI renders state and sends intents; it does no money math.
- **One source of types.** Every type that crosses the boundary is defined once in Rust and generated for TypeScript with `ts-rs`.
- **Exchange abstraction.** Hyperliquid sits behind an `Exchange` trait, so the venue can be swapped.
- **Measured performance** (`cargo test --release --lib bench_order_path -- --ignored --nocapture`): about 53 µs per order for preview, risk check and signature, and about 1.3 µs for an order book view.

### Where your data lives
| What | Where |
|---|---|
| Settings, market cache, journal, rules | `~/Library/Application Support/com.ltx.terminal/ltx.sqlite` |
| Agent and API keys | macOS Keychain |
| Logs (no secrets) | `~/Library/Logs/com.ltx.terminal/` |
| Exports and session reports | `~/Downloads/LTX/` |

## Build from source

Prerequisites: macOS 12 or later, Xcode Command Line Tools, [Rust](https://rustup.rs) (stable), Node.js 20 or later and [pnpm](https://pnpm.io).

```bash
git clone https://github.com/Linus72/ltx-desktop.git
cd ltx-desktop
pnpm install
pnpm tauri dev
```

Release build, universal binary and DMG:

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
pnpm tauri build --target universal-apple-darwin
```

Signed and notarized release with the update package and `latest.json` (needs a Developer ID, a `notarytool` keychain profile and the updater key from `pnpm tauri signer generate`):

```bash
APPLE_SIGNING_IDENTITY="Developer ID Application: …" NOTARY_PROFILE=… NOTES_FILE=notes.md scripts/release-macos.sh --publish
```

Checks:

```bash
cd src-tauri && cargo test && cargo clippy --all-targets && cd ..
pnpm tsc --noEmit && pnpm lint
```

After changing Rust types that cross the boundary, regenerate the TypeScript bindings:

```bash
pnpm gen:types
```

### Project layout
```
src/                 React UI (pages, components, stores)
src/bindings/        TypeScript types generated from Rust
src-tauri/src/
  hl/                Hyperliquid client: info, WebSocket, signing, exchange API
  market/            Universe, order book, candles, indicators, alerts
  trading/           Order building, preview, risk check, risk engine, wallet actions
  journal/           Trade capture, analytics, export
  account/           Wallet modes, agent keys, account streams
  ledger.rs          Ledger over USB
  arbitrum.rs        Minimal Arbitrum RPC client for Ledger deposits
```

## Status

LTX is **beta** software. Signing is verified against the official Hyperliquid SDK test vectors, and the risk engine and journal are covered by unit tests. The full order lifecycle with real funds has seen limited real-world use so far. Start on Testnet, then go small.

Planned: more languages, more indicators, and Windows and Linux builds (Tauri supports both).

## FAQ

**Is LTX affiliated with Hyperliquid?**
No. It is an independent client for Hyperliquid's public API.

**Does LTX take a fee?**
No. There are no builder fees and no hidden spreads. You pay Hyperliquid's normal trading fees and nothing else.

**Can LTX move my funds?**
The agent key can place and cancel orders, but it cannot withdraw. Withdrawals and transfers always need your main wallet's signature.

**Why macOS only?**
The focus so far is a polished native Mac app. The core is portable, so contributions for other platforms are welcome.

## Contributing

Issues and pull requests are welcome. Please run the checks above before opening a PR. Never commit keys, `.env` files or local databases.

## Disclaimer

LTX is provided "as is", without warranty of any kind (see LICENSE). Trading perpetual futures with leverage carries a high risk of loss. Nothing in this project is financial advice. You alone are responsible for your trades, your keys and compliance with the rules that apply where you live.

## License

Licensed under the [Apache License 2.0](LICENSE). The names "LTX" and "Local Trading Exchange" and the LTX logo are not covered by the license. Third-party notices are in [NOTICE](NOTICE).

Charts by [TradingView Lightweight Charts™](https://www.tradingview.com/lightweight-charts/), Copyright © TradingView, Inc. Coin icons by web3icons, UI icons by Lucide, typeface Inter.
