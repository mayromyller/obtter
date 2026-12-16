# obtter-react-native

**English** · [Português (Brasil)](README.pt-BR.md)

Sends the network traffic, performance metrics (FPS, memory and CPU) and native logs of a React Native app to the obtter desktop inspector.

Outside `__DEV__`, `connect()` does nothing.

## Install

The package is not on npm yet. Pack it in the obtter repository and install it in your app:

```bash
# in the obtter repository
pnpm --dir packages/sdk-react-native pack
# in your app
npm install /path/to/obtter-react-native-0.3.0.tgz
```

On Android, the package includes a Kotlin native module, linked by autolinking. **Rebuild the app** after installing (`npx react-native run-android`): reloading the JavaScript is not enough. There is no native code on iOS.

## Usage

At the top of your entry file (`index.js`), before importing the app:

```ts
import Obtter from 'obtter-react-native'

if (__DEV__) {
  Obtter.connect({ appName: 'My Store' })
}
```

| Option | Default | Purpose |
|---|---|---|
| `appName` | required | Identify the app in the desktop |
| `host` | `'localhost'` | Your computer's IP, when the device is on Wi-Fi |
| `port` | `8552` | Desktop port |
| `ignoreUrls` | `[]` | URL fragments or regular expressions not to capture |
| `redactHeaders` | `[]` | Headers sent as `***` |
| `maxBodyBytes` | 2 MB | Limit per body |
| `performance` | `true` | Collect FPS, memory and CPU |
| `nativeLogs` | `true` | Send the app's native logs (Android) |

`Obtter.disconnect()` closes the connection and removes the instrumentation.

On Android, emulator or USB: `adb reverse tcp:8552 tcp:8552`.

## What is captured

Everything that goes through `XMLHttpRequest`: React Native's `fetch`, axios and libraries built on them.

Not captured: native networking libraries, images loaded by native components, and requests made before `connect()`.

For binaries and files, only type, name and size are sent.

Headers such as `Authorization` are sent as they are, unless listed in `redactHeaders`.

## Metrics

Collected every second, only while the desktop is connected and the app is in the foreground. They are not queued: what happens while disconnected is never sent.

| Metric | Android | iOS |
|---|---|---|
| UI FPS | Main thread frames (`Choreographer`) | not measured |
| JS FPS | `requestAnimationFrame` on the JS thread | same |
| Memory | Process resident memory (RSS) | not measured |
| CPU | Process CPU time; 100% = one core, as in `top` | not measured |

Rates use the time that actually elapsed: after the JS thread freezes, the next sample covers the whole freeze, with JS FPS close to zero.

Measuring has a cost: `requestAnimationFrame` wakes the JS thread on every frame, and `Choreographer` wakes the main thread. To turn it off, pass `performance: false`.

## Native logs

On Android 7.0 or newer, while the desktop is connected, the SDK reads the app's own logcat (`logcat --pid`): native modules, React Native internals and libraries such as OkHttp. JavaScript `console.log` also shows up there, with the tag `ReactNativeJS`; the desktop hides those lines by default.

- Lines written before `connect()`, or while the desktop was away, are recovered from Android's log buffer, as long as Android still keeps them. A reload does not send them twice.
- A stack trace (`Log.e(tag, message, throwable)`) arrives as one entry, with the time it was written.
- After a native crash, the next launch sends the crash stack from Android's crash buffer, once, marked as the previous run.
- The native side keeps up to 20,000 lines while the JS thread is busy or the app is in the background, and reports how many it had to drop. Logs never enter the queue of network events.
- Not captured: other processes (for example `ActivityManager`), and iOS.

Capturing has a cost: one `logcat` process runs while the desktop is connected. To turn it off, pass `nativeLogs: false`.
