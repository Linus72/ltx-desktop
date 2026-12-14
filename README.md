<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo/ltx-logo-dark.svg">
  <img src="assets/logo/ltx-logo-light.svg" alt="LTX" height="72">
</picture>

### Local Trading Exchange

**The local-first trading terminal for Hyperliquid.**<br>
A native macOS app with a Rust core. Non-custodial. No server, no account, no telemetry.

<br>

<a href="https://github.com/Linus72/ltx-desktop/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset="https://img.shields.io/badge/Download_for_macOS-FFFFFF?style=for-the-badge&logo=apple&logoColor=000"><img alt="Download for macOS" src="https://img.shields.io/badge/Download_for_macOS-000000?style=for-the-badge&logo=apple&logoColor=fff"></picture></a>

[![Platform](https://img.shields.io/badge/macOS-12%2B-111?logo=apple&logoColor=white)](#install)
[![Rust core](https://img.shields.io/badge/core-Rust-B7410E?logo=rust&logoColor=white)](#architecture)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)
[![License](https://img.shields.io/badge/license-Apache--2.0-E5E5EA)](LICENSE)
[![Status](https://img.shields.io/badge/status-beta-orange)](#status)

[Install](#install) · [What's new](#whats-new-in-11) · [Features](#features) · [Privacy](#privacy) · [Security](#security-model) · [Architecture](#architecture) · [Build](#build-from-source) · [FAQ](#faq)

</div>

> [!WARNING]
> LTX is beta software. Trading perpetuals with leverage can cost you all of the money you put in, and bugs can make it worse. Use it at your own risk, start on Testnet and only trade amounts you can afford to lose. See the [disclaimer](#disclaimer).

<br>

![LTX trading screen: chart, order book, trades and the order panel with three take profits and their expected profit](.github/assets/trade.png)

<table>
  <tr>
    <td width="33%" valign="top">
      <b>Straight to the exchange</b><br>
      <sub>LTX talks directly to the Hyperliquid API. No LTX server in between, no account, no fee on top.</sub>
    </td>
    <td width="33%" valign="top">
      <b>Keys never touch the UI</b><br>
      <sub>Signing happens in the Rust core. Keys live in the macOS Keychain or on your Ledger, nowhere else.</sub>
    </td>
    <td width="33%" valign="top">
      <b>About 53 µs per order</b><br>
      <sub>Preview, risk check and signature in the core, sent over the already open WebSocket.</sub>
    </td>
  </tr>
  <tr>
    <td width="33%" valign="top">
      <b>Up to five take profits</b><br>
      <sub>Each target closes its own share of the position. You see size and profit of every target before you send.</sub>
    </td>
    <td width="33%" valign="top">
      <b>Discipline built in</b><br>
      <sub>Optional risk engine before every signature: fixed risk, daily loss limit, loss-streak pause, tilt detection.</sub>
    </td>
    <td width="33%" valign="top">
      <b>A journal that writes itself</b><br>
      <sub>Every trade captured from your fills, in USD and in R, with chart snapshots and analytics.</sub>
    </td>
  </tr>
</table>

## Why LTX

Most trading front ends are websites. Your keys live in a browser extension, every click travels through someone else's server, and your strategy is one tab away from a phishing page. LTX takes the opposite route:

- **Your Mac is the exchange terminal.** LTX talks directly to the Hyperliquid API. There is no LTX server, no account, no telemetry and no fee on top of the exchange.
- **Keys never touch the UI.** Signing happens in a Rust process. Keys live in the macOS Keychain and nowhere else: not in the web view, not in logs, not in the database.
- **You decide what leaves your Mac.** Besides Hyperliquid, every connection is listed on the first start and can be switched off. See [Privacy](#privacy).
- **Built for speed.** The order path (preview, risk check and signature) takes about **53 µs** in the core, and market data reaches the screen at 60 fps.

## What's new in 1.1

The Pro tools are here, free for everyone. No license, no account, nothing to unlock.

- **Stealth stops.** Your stop stays on your Mac instead of in the order book, with an emergency stop further away on the exchange the whole time. When you quit LTX, before your Mac goes to sleep, or after a connection loss of more than 30 seconds, LTX turns it into a real stop on the exchange.
- **Automations.** Stop to breakeven at +x R, partial profits, a time stop and trailing, on the exchange or locally. Automations only ever tighten a stop.
- **Algo orders.** Local TWAP and iceberg, a pair ticket for two markets at once and a carry ticket for spot against perp.
- **Screener, events and analytics.** A screener with filters and alerts, an event calendar with a news lock, HIP-3 trading hours, an execution report, portfolio risk and a tax export.
- **Telegram remote control, Touch ID and plugins.** See [Pro tools](#pro-tools).

## What's new in 1.0

- **Glass by default.** A fresh install starts in Glass, black liquid glass with SF Pro. Eight more themes are one click away in *Settings → Appearance*.
- **Multiple take profits.** Up to five targets per order or position, each closing a share you choose (for example 30 %, 20 % and 50 %). Market orders get their targets right after the fill, limit orders once they are filled.
- **Profit and loss before you trade.** The order panel, the confirmation and the position dialog show what you win at each take profit and what you lose at the stop, in USDC and in percent of your margin.
- **Edit TP/SL on open positions**, with a preview before you save.
- **An order panel that explains itself.** Short help for every order type and option, plus a guide to the most important terms.
- **A start screen that asks first.** A short risk notice, then a list of every connection besides Hyperliquid with a switch for each.
- **Risk rules are opt-in.** All rules start switched off. Turn on the ones you want.

<table>
  <tr>
    <td width="50%"><img src=".github/assets/order-tps.png" alt="Order panel with three take profits, their shares and expected profit"></td>
    <td width="50%"><img src=".github/assets/connections.png" alt="First start: choose which connections besides Hyperliquid LTX may use"></td>
  </tr>
  <tr>
    <td align="center"><sub>Three take profits with share and profit</sub></td>
    <td align="center"><sub>First start: you choose the connections</sub></td>
  </tr>
</table>

## Features

### Trading
- **Order types:** Limit (GTC, IOC, post-only), Market with slippage cap, Stop and Take-Profit (market or limit), Scale orders, TWAP
- **TP/SL attached to the entry** and placed on the exchange, with up to five partial take profits and the expected profit or loss for each level
- **Position tools:** modify, cancel, cancel all, close (full or partial), reverse, edit TP/SL with a preview, leverage and cross/isolated margin
- **Kill switch** (cancel everything and flatten) and **dead-man switch** (scheduled cancel on disconnect)
- **Every market Hyperliquid lists:** all perps across all perp DEXs (including HIP-3 markets such as stocks, indices and commodities), all spot pairs and HIP-4 outcomes (read-only). New listings appear within seconds.
- **Help where you need it:** every order type and option has a short explanation, and a built-in guide walks you through your first trade
- **Live latency readout** for each order: core time, exchange round trip and transport

### Pro tools
Free for everyone. Every order these tools send goes through the same risk check as a manual order.

- **Stealth stops:** a local stop watched by the core (mark, mid or last price), plus an emergency stop on the exchange, by default at twice the distance from your entry and always at a safe distance from liquidation. LTX turns stealth stops into real exchange stops when you quit, before sleep, after a connection loss of more than 30 seconds or with one click, and by default keeps your Mac awake while a plan is open.
- **Position plans and automations:** stop to breakeven at +x R, partial profits, a time stop, trailing on the exchange or locally, and bracket targets that close the position in steps. Automations only ever tighten a stop, and every step is logged in the plan and the journal.
- **Algo orders:** local TWAP and iceberg with slices sized above the exchange minimum, a pair ticket with a ratio chart for two markets at once, and a carry ticket for spot against perp. Running orders can be paused and cancelled, and after a restart LTX asks whether to resume them.
- **Screener:** all markets with filters, relative volume, open interest change and alerts
- **Events and sessions:** an event calendar with ICS and CSV import, an optional news lock that blocks or warns before and after important dates, and trading hours for HIP-3 markets
- **Outcome markets (HIP-4):** expiry and implied probability, read-only
- **Analytics:** an execution report with slippage by order type, portfolio correlation and beta-weighted exposure, and a CSV export for your taxes
- **Telegram remote control:** status, positions, orders, close-all, cancel-all, a trading lock and alerts on your phone. LTX only answers in the chat you allowed, and the bot token lives in the Keychain. Off until you set it up.
- **Touch ID and app lock:** confirm large Mainnet orders, risk rule changes, network switches and keys with Touch ID, and lock LTX after a period of inactivity. Stops keep running while LTX is locked.
- **Plugins:** your own indicators and panels in a sandbox without network access, read-only. The plugin API is described in [docs/PLUGINS.md](docs/PLUGINS.md) (German).

### Market data
- Candlestick charts from 1m to 1M with MA, EMA, Bollinger Bands, VWAP, RSI and MACD, drawing tools and a log scale
- Order book with price grouping and depth bars, a trades tape with size filter and cumulative volume delta (CVD)
- Mark and oracle prices, 24h stats, open interest, funding with countdown, and a funding page that compares venues
- Markets overview with gainers, losers, new listings, categories, favorites and a command palette (⌘K)

### Risk engine
Enforced in the Rust core before any signature. The UI only displays state. Every rule is optional and starts switched off.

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

**Change lock (optional):** tightening a rule takes effect immediately, while loosening one waits until the next trading day (timestamped in SQLite).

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

A guided setup under *Settings → Wallets & accounts* compares the options and walks you through each one step by step. Also included: sub-accounts, spot ⇄ perp transfers, withdrawals, vaults and HYPE staking.

### Make it yours
- Nine themes (Glass by default, plus Glass Light, LTX, Broker, Amber, Night, Graphite, OLED and Light), from flat terminal to floating liquid glass, any accent color (it recolors the logo and the Dock icon too), compact or comfortable density, and red-up/green-down if that is your convention
- Layout presets (Standard, Pro, Scalper, Compact, Chart focus) with resizable panels and the order panel on either side
- Remappable hotkeys, price alerts, sounds and macOS notifications for fills and new listings
- First-run onboarding and a guided tour
- **English and German.** LTX follows your macOS language, and you can switch it any time under *Settings → Appearance*.

<table>
  <tr>
    <td width="33%"><img src=".github/assets/guide.png" alt="Built-in guide that explains order types, margin modes and TP/SL"></td>
    <td width="33%"><img src=".github/assets/wallets.png" alt="Guided wallet setup"></td>
    <td width="33%"><img src=".github/assets/design.png" alt="Themes and accent color"></td>
  </tr>
  <tr>
    <td align="center"><sub>A guide to every order type</sub></td>
    <td align="center"><sub>Guided wallet setup</sub></td>
    <td align="center"><sub>Themes and accent colors</sub></td>
  </tr>
</table>

## Install

1. Download `LTX_<version>_universal.dmg` from the [latest release](../../releases/latest). It runs natively on Apple Silicon and Intel, macOS 12 or later.
2. Open the DMG and drag **LTX** into **Applications**.
3. Launch LTX. Builds are signed with an Apple Developer ID and notarized by Apple, so macOS opens them without warnings.

On the first start LTX shows a short risk notice and lets you choose which connections besides Hyperliquid it may use. In the onboarding you then pick **Testnet** (practice money) or **Mainnet** (real money). Mainnet only activates after an explicit confirmation and can be locked again with one click (see [Security model](#security-model)).

### Updates
LTX can keep itself up to date. Shortly after launch and every six hours it checks [Releases](../../releases) for a newer version, verifies the update against the signing key built into the app, installs it in the background and shows **Restart** in the status bar. Nothing restarts on its own, and open orders and positions stay on the exchange. You can turn automatic updates off on the first start or later under *Settings → About LTX*, and check manually there.

### First steps
1. Follow the onboarding: pick a theme, a layout and the network, then connect a wallet.
2. Fund the account. Hyperliquid requires at least **5 USDC** per deposit; anything less is lost.
3. Turn on the risk rules you want under *Settings → Risk rules*. Turning rules on is instant.
4. New to LTX? Trade on Testnet first. You can switch networks any time under *Settings → Network*.

## Privacy

LTX has no server of its own and collects nothing. These are all the places it can connect to:

| Host | What for | When | Your choice |
|---|---|---|---|
| `api.hyperliquid.xyz`, `api.hyperliquid-testnet.xyz` | Prices, account data and orders | While LTX runs | Required |
| GitHub (`github.com` and its download host) | Signed updates | Shortly after launch and every six hours | Switch off on the first start or in *Settings → About LTX* |
| Cloudflare DNS (`1.1.1.1`, `1.0.0.1`) | DNS over HTTPS, for networks that block Hyperliquid | Only when turned on and the normal DNS fails | Off by default |
| WalletConnect relay | Pairing and signing with a WalletConnect wallet | Only when you use WalletConnect | Not used otherwise |
| Arbitrum RPCs (`arb1.arbitrum.io`, `sepolia-rollup.arbitrum.io`) | Ledger deposits through the Arbitrum bridge | Only when you deposit with a Ledger | Not used otherwise |
| `api.telegram.org` | Telegram remote control and alerts | Only when you set up a bot | Off by default |
| `127.0.0.1` | Local page for the Phantom extension | Only while you connect Phantom | Stays on your Mac |

The web view runs under a strict Content Security Policy, so the UI itself cannot reach anything else. Plugins run in a sandbox with no network access at all.

## Security model

- **Agent keys.** Your main wallet (Ledger, Phantom, WalletConnect) signs one `approveAgent` action. After that, a local agent key signs orders. That key can trade, but it **cannot withdraw**. Withdrawals and transfers are signed by your main wallet every time.
- **Keys only in Rust and the Keychain.** Never in the web view, in logs, in SQLite or in the repository.
- **Signatures are verified before sending.** Every wallet or Ledger signature is checked against the digest the core computed itself.
- **A risk check before every signature,** with no exceptions for one-click or hotkeys.
- **Exact decimals.** Prices and sizes use `rust_decimal`, never floating point. They cross the UI boundary as strings.
- **A short network allowlist.** The core only talks to the hosts listed under [Privacy](#privacy).
- **Touch ID for what matters.** Large Mainnet orders, risk rule changes, network switches and keys can require Touch ID, and LTX can lock itself after a period of inactivity.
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
| Agent and API keys, Telegram bot token | macOS Keychain |
| Plugins | `~/Library/Application Support/com.ltx.terminal/plugins/` |
| Logs (no secrets) | `~/Library/Logs/com.ltx.terminal/` |
| Exports, session reports and tax export | `~/Downloads/LTX/` |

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
  pro/               Stealth stops, position plans, automations, emergency stops
  algo/              Local TWAP and iceberg, pair and carry tickets
  screener/          Market screener and alerts
  report/            Execution report, portfolio risk, tax export
  remote/            Telegram remote control
  plugins.rs         Plugin loader and sandbox
  account/           Wallet modes, agent keys, account streams
  ledger.rs          Ledger over USB
  arbitrum.rs        Minimal Arbitrum RPC client for Ledger deposits
```

## Status

LTX is **beta** software. Signing is verified against the official Hyperliquid SDK test vectors, and the risk engine, the take-profit split and the journal are covered by unit tests. The full order lifecycle with real funds has seen limited real-world use so far. The Pro tools are covered by unit tests and read-only live checks, but have not yet been through a full run with real orders on Testnet, and stealth stops and local automations only work while LTX is running. Start on Testnet, then go small.

Planned: more languages, more indicators, and Windows and Linux builds (Tauri supports both).

## FAQ

**Is LTX affiliated with Hyperliquid?**
No. It is an independent client for Hyperliquid's public API.

**Can I use LTX from any country?**
Not necessarily. Hyperliquid's terms of use exclude certain countries and persons, and some countries restrict trading crypto derivatives. LTX does not check where you are. Only use it where Hyperliquid's terms and the law that applies to you allow it. See the [disclaimer](#disclaimer).

**Is there a paid Pro version?**
No. Since 1.1 every tool, including stealth stops, automations, algo orders, the screener, Telegram and plugins, is free for everyone under the Apache 2.0 license.

**Does LTX take a fee?**
No. There are no builder fees and no hidden spreads. You pay Hyperliquid's normal trading fees and nothing else.

**Can LTX move my funds?**
The agent key can place and cancel orders, but it cannot withdraw. Withdrawals and transfers always need your main wallet's signature.

**Do partial take profits on limit orders need LTX to stay open?**
Yes. LTX places the extra targets itself once the limit order is filled, so keep it running until then. Market orders get all targets right away, and a single take profit is attached on the exchange as usual.

**Does LTX send any data about me?**
No. There is no telemetry and no LTX server. The only connections are the ones listed under [Privacy](#privacy), and all except Hyperliquid can be switched off or are only used when you start them.

**Why macOS only?**
The focus so far is a polished native Mac app. The core is portable, so contributions for other platforms are welcome.

## Contributing

Issues and pull requests are welcome. Please run the checks above before opening a PR. Never commit keys, `.env` files or local databases.

## Disclaimer

LTX is provided "as is", without warranty of any kind (see LICENSE). Trading perpetual futures with leverage carries a high risk of loss. Nothing in this project is financial advice. You alone are responsible for your trades, your keys and compliance with the rules that apply where you live.

LTX does not check where you are or who you are. Hyperliquid's terms of use exclude certain countries and persons. Do not use LTX where those terms, sanctions or the law that applies to you do not allow it. DNS over HTTPS is meant for networks that block Hyperliquid by mistake or by policy, not for getting around restrictions that apply to you.

## License

Licensed under the [Apache License 2.0](LICENSE). The names "LTX" and "Local Trading Exchange" and the LTX logo are not covered by the license. Third-party notices are in [NOTICE](NOTICE).

Charts by [TradingView Lightweight Charts™](https://www.tradingview.com/lightweight-charts/), Copyright © TradingView, Inc. Coin icons by web3icons, UI icons by Lucide, typeface Inter.
