<div align="center">

<img src=".github/assets/logo.png" alt="obtter logo" width="112" height="112">

# obtter

**Desktop inspector for React Native apps: live network traffic, performance (FPS, memory, CPU) and native logs.**

[![License: MIT](https://img.shields.io/badge/license-MIT-ff8a5c.svg)](LICENSE)
[![Status: early development](https://img.shields.io/badge/status-early%20development-0d1719.svg)](#roadmap)
[![Built with Tauri and Svelte](https://img.shields.io/badge/built%20with-Tauri%20%2B%20Svelte-24c8db.svg)](#how-it-works)

[Features](#features) · [Getting started](#getting-started) · [Connect your app](#connect-your-app) · [Development](#development) · [Roadmap](#roadmap)

<img src=".github/assets/social-preview.png" alt="obtter: real-time network inspector and logs for React Native/Expo apps. The Overview window shows live FPS, memory and CPU charts above a list of captured network requests" width="900">

</div>

## About

obtter is a desktop app that shows what your React Native app is doing while you develop it. A small SDK in your app streams every HTTP request, a live performance sample and the app's native logs to obtter. You see them in one window, for one or several devices at once.

Everything stays on your machine, in memory. Nothing is sent anywhere else.

> [!NOTE]
> obtter is in early development (`0.1.0`). The SDK is not on npm yet, and the interface is currently in Portuguese.

## Features

**Overview.** Performance, network and native logs side by side, with the request detail next to them.

**Network Inspector**
- Captures everything that goes through `XMLHttpRequest`: React Native's `fetch`, axios and libraries built on them.
- One chronological list, virtualized so long sessions stay fast.
- Search by URL and filter by method and status (`2xx` to `5xx`, pending, failed, interrupted).
- Request and response headers and bodies: text, JSON, forms and binary metadata.
- Failures, timeouts and cancellations shown as such, not as empty responses.
- Copy a response body or the whole request as cURL.
- Keyboard driven (see [shortcuts](#keyboard-shortcuts)).

**Performance**
- UI FPS, JS FPS, memory and CPU, sampled every second.
- A card per metric with a sparkline, and a chart over 30 s, 1 min or 5 min.
- Freezes are visible: after the JS thread blocks, the next sample covers the whole stall.

**Native Logs**
- The app's own logcat on Android: native modules, React Native internals and libraries such as OkHttp.
- A stack trace arrives as one entry, with the time it was written, down to the microsecond.
- When a native crash takes the app down, its stack shows up on the next launch, marked as the previous run, once.
- Search the tag and the message, and filter by level. `console.log` lines (tag `ReactNativeJS`) are hidden by default.
- Copy the message, the logcat line, or a summary ready to paste into a conversation with an agent.

**Devices.** Connect several devices at once and look at all of them or just one.

**Local by default.** The desktop only accepts connections from the same machine. Devices on Wi-Fi need you to turn network access on.

## How it works

```mermaid
flowchart LR
  app["React Native app<br/>+ obtter-react-native"] -- "WebSocket · port 8552" --> core["obtter backend<br/>(Rust, Tauri)"]
  core -- "batched updates" --> ui["obtter UI<br/>(Svelte)"]
```

- **SDK** ([`packages/sdk-react-native`](packages/sdk-react-native/README.md)): wraps `XMLHttpRequest` and samples performance. On Android, a small Kotlin module reads UI frames, memory, CPU and the app's own logcat. It queues network events while offline and reconnects on its own.
- **Core** (`crates/obtter-core/`): runs the WebSocket server and keeps a bounded in-memory store per device. It doesn't depend on Tauri.
- **Desktop backend** (`src-tauri/`): hosts the core in the Tauri app and sends the UI only what changed.
- **UI** (`src/`): Svelte 5 interface rendered by Tauri's webview.
- **Protocol** ([`protocol/fixtures`](protocol/fixtures)): one JSON example per event. Both the SDK and the core test against them.

### Platform support

| | Android | iOS |
|---|:---:|:---:|
| Network | ✅ | ✅ |
| JS FPS | ✅ | ✅ |
| UI FPS, memory, CPU | ✅ | — |
| Native logs | ✅ (7.0+) | — |

The desktop app is developed and tested on Linux. Tauri also builds for macOS and Windows, but those are untested.

## Getting started

### Requirements

- [Node.js](https://nodejs.org) 22 and [pnpm](https://pnpm.io) 10
- [Rust](https://www.rust-lang.org/tools/install) (stable)
- The [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS. On Linux this includes `webkit2gtk-4.1`.

### Run the desktop app

```bash
pnpm install
pnpm tauri dev
```

To build an installable package (`.deb`, `.rpm`, AppImage and so on), run `pnpm tauri build`. The output goes to `target/release/bundle/`.

## Connect your app

**1. Install the SDK.** It is not on npm yet, so pack it from this repository:

```bash
# in this repository
pnpm --dir packages/sdk-react-native pack

# in your app
npm install /path/to/obtter-react-native-0.3.0.tgz
```

On Android, **rebuild the app** after installing (`npx react-native run-android`, or a development build with Expo). The SDK ships native code, so reloading JavaScript is not enough.

**2. Connect** at the top of your entry file, before importing the app:

```ts
import Obtter from 'obtter-react-native'

if (__DEV__) {
  Obtter.connect({ appName: 'My Store' })
}
```

Outside `__DEV__`, `connect()` does nothing. `Obtter.disconnect()` closes the connection and removes the instrumentation.

| Option | Default | Purpose |
|---|---|---|
| `appName` | required | Name shown in obtter |
| `host` | `'localhost'` | Your computer's IP, when the device is on Wi-Fi |
| `port` | `8552` | obtter's port |
| `ignoreUrls` | `[]` | URL fragments or regular expressions not to capture |
| `redactHeaders` | `[]` | Headers sent as `***` |
| `maxBodyBytes` | 2 MB | Limit per body |
| `performance` | `true` | Collect FPS, memory and CPU |
| `nativeLogs` | `true` | Send the app's native logs (Android) |

**3. Reach the desktop** from where the app runs:

| Where the app runs | What to do |
|---|---|
| Android emulator or USB device | `adb reverse tcp:8552 tcp:8552` |
| iOS Simulator | Nothing: `localhost` works |
| Device on Wi-Fi | In obtter, open the connection status at the bottom of the sidebar and check *Permitir conexões da rede* (allow network connections). Pass the IP shown there as `host`. |

The same panel picks which device to show: all of them or a single one.

## Keyboard shortcuts

**Network**

| Key | Action |
|---|---|
| `↑` `↓` | Move through requests |
| `Enter` / `Esc` | Open / close the detail |
| `/` | Search the URL |
| `c` / `u` | Copy the response body / the cURL |
| `x`, `x` | Clear (respects the selected device) |

**Native Logs**

| Key | Action |
|---|---|
| `↑` `↓` | Move through log entries |
| `Enter` / `Esc` | Open / close the detail |
| `/` | Search the tag and the message |
| `c` | Copy the message |
| `x`, `x` | Clear (respects the selected device) |

**Performance:** with a chart focused, `←` `→` step through samples and `Esc` returns to the current value.

## Privacy and limits

- Data lives only in memory and is gone when obtter closes: up to 1,000 requests or 100 MB, bodies above 2 MB truncated, 5 minutes of metrics per device, and 10,000 log entries or 10 MB per device (messages above 32 KB truncated).
- For binary bodies and files, the SDK sends only type, name and size.
- Headers such as `Authorization` are shown on screen and in copied cURL commands. List them in `redactHeaders` to hide them.
- Native logs can contain tokens and personal data. They are not masked; like everything else, they stay in memory.
- When network access is on there is **no authentication**, so turn it on only on networks you trust.
- The port can be changed with the `OBTTER_PORT` environment variable.

## Development

```bash
pnpm test && pnpm check                       # desktop UI
pnpm --dir packages/sdk-react-native test     # SDK
pnpm --dir packages/sdk-react-native check
cargo test --workspace                        # core and desktop backend
```

You don't need a phone to try changes. With obtter open, these scripts act like connected devices:

```bash
pnpm simulate:network        # request scenarios from two devices; accepts "burst" and "keep"
pnpm simulate:performance    # metrics from several devices; pass seconds (0 = until Ctrl+C)
pnpm simulate:logs           # native logs from three devices, with a burst; pass seconds (0 = until Ctrl+C)
```

There is also a minimal React Native app in [`example/`](example/README.md) for testing the SDK end to end.

| Path | What's there |
|---|---|
| `src/` | Desktop UI (Svelte) |
| `crates/obtter-core/` | Core: WebSocket server and in-memory stores (Rust) |
| `src-tauri/` | Desktop backend (Rust, Tauri 2) |
| `packages/sdk-react-native/` | React Native SDK |
| `protocol/fixtures/` | Protocol examples |
| `example/` | Example React Native app |
| `scripts/` | Device simulators |

## Roadmap

- [x] Network Inspector
- [x] Live performance (FPS, memory, CPU)
- [x] Overview
- [x] Native Logs
- [ ] Pause and resume capture
- [ ] Publish the SDK to npm

## Contributing

Issues and pull requests are welcome. Before opening a pull request, run the checks in [Development](#development). Commit messages follow [Conventional Commits](https://www.conventionalcommits.org) and are written in English.

## License

[MIT](LICENSE) © 2026 mayromyller
