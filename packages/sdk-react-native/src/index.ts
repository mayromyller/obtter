import { AppState, NativeModules, Platform } from 'react-native'
import { createClient, type ConnectOptions } from './client'
import { NATIVE_LOGS_MODULE, nativeLogsModule } from './logs/native'
import { NATIVE_MODULE, nativePerformance } from './performance/native'

export type { ConnectOptions }

declare const __DEV__: boolean

function deviceName(): string {
  const constants = Platform.constants as { Model?: string }
  if (constants?.Model) return constants.Model
  if (Platform.OS === 'ios') return (Platform as { isPad?: boolean }).isPad ? 'iPad' : 'iPhone'
  return Platform.OS
}

function scriptURL(): string | undefined {
  const source = (NativeModules as any)?.SourceCode
  return source?.getConstants?.().scriptURL ?? source?.scriptURL
}

const Obtter = createClient(() => ({
  dev: typeof __DEV__ !== 'undefined' && __DEV__,
  device: { name: deviceName(), platform: Platform.OS, osVersion: String(Platform.Version) },
  scriptURL: scriptURL(),
  XMLHttpRequest,
  createSocket: (url) => new WebSocket(url) as any,
  warn: (message) => console.warn(message),
  performance: {
    native: nativePerformance(NativeModules[NATIVE_MODULE]),
    requestAnimationFrame: (callback) => requestAnimationFrame(callback),
    cancelAnimationFrame: (id) => cancelAnimationFrame(id),
    monotonic: () => globalThis.performance?.now?.() ?? Date.now(),
    appState: AppState,
  },
  nativeLogs: { native: nativeLogsModule(NativeModules[NATIVE_LOGS_MODULE]) },
}))

export const { connect, disconnect } = Obtter
export default Obtter
