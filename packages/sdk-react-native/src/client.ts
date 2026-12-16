// A API pública sem dependência direta do React Native, para poder ser testada.
import { Connection, type Socket } from './connection'
import { LOG_REASONS, LogPump, type NativeLogsModule } from './logs/pump'
import { install } from './network/interceptor'
import { Sampler, type NativePerformance } from './performance/sampler'
import { PROTOCOL_VERSION } from './protocol'

export const SDK_VERSION = '0.3.0'

export interface ConnectOptions {
  /** Identifica o app no desktop. */
  appName: string
  /** `localhost` com `adb reverse`; o IP do computador por Wi-Fi. */
  host?: string
  port?: number
  /** URLs que contenham o texto, ou casem com a expressão, não são capturadas. */
  ignoreUrls?: (string | RegExp)[]
  /** Headers enviados como `***`, por exemplo `authorization`. */
  redactHeaders?: string[]
  maxBodyBytes?: number
  /** FPS, memória e CPU, coletados só com o desktop conectado e o app em primeiro plano. Padrão: `true`. */
  performance?: boolean
  /** Logs nativos do app (logcat do próprio processo, só no Android), com o desktop conectado. Padrão: `true`. */
  nativeLogs?: boolean
}

export interface AppStateLike {
  currentState: string | null
  addEventListener(type: 'change', listener: (state: string) => void): { remove(): void }
}

export interface PerformanceEnvironment {
  /** `null` sem o módulo nativo (iOS, ou app que não foi recompilado). */
  native: NativePerformance | null
  requestAnimationFrame: (callback: () => void) => number
  cancelAnimationFrame: (id: number) => void
  /** Relógio monotônico, em ms. */
  monotonic: () => number
  appState: AppStateLike
}

export interface NativeLogsEnvironment {
  /** `null` sem o módulo nativo (iOS, ou app que não foi recompilado). */
  native: NativeLogsModule | null
}

export interface Environment {
  dev: boolean
  device: { name: string; platform: string; osVersion: string }
  /** URL de onde o Metro serviu o código, se conhecida. */
  scriptURL?: string
  XMLHttpRequest: { prototype: any }
  createSocket: (url: string) => Socket
  warn: (message: string) => void
  /** Ausente, não há coleta de métricas. */
  performance?: PerformanceEnvironment
  /** Ausente, não há captura de logs nativos nem status. */
  nativeLogs?: NativeLogsEnvironment
}

function logsReason(enabled: boolean, platform: string): string {
  if (!enabled) return LOG_REASONS.disabled
  if (platform === 'ios') return LOG_REASONS.ios
  if (platform !== 'android') return LOG_REASONS.platform
  return LOG_REASONS.missing
}

/** Só endereços do próprio Metro; padrões amplos esconderiam APIs reais. */
export function metroPattern(scriptURL: string | undefined): RegExp {
  const origin = /^https?:\/\/[^/]+/.exec(scriptURL ?? '')?.[0]
  const host = origin
    ? origin.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
    : 'https?://(localhost|127\\.0\\.0\\.1|10\\.0\\.2\\.2):8081'
  return new RegExp(`^${host}/(symbolicate|open-url|open-stack-frame|status|logs)([/?]|$)`)
}

const GLOBAL = '__obtterDisconnect'

export function createClient(environment: () => Environment) {
  // Guardado no global: no Fast Refresh o módulo é recriado, mas a conexão antiga continua.
  const scope = globalThis as unknown as Record<string, (() => void) | undefined>

  function disconnect(): void {
    scope[GLOBAL]?.()
    delete scope[GLOBAL]
  }

  function connect(options: ConnectOptions): void {
    try {
      const env = environment()
      if (!env.dev) return
      disconnect()

      const session = Math.random().toString(36).slice(2, 8)
      let sampler: Sampler | undefined
      let pump: LogPump | undefined
      let open = false
      let foreground = true
      // A coleta só roda com alguém olhando: conexão aberta e app em primeiro plano.
      const update = () => {
        try {
          if (open && foreground) sampler?.start()
          else sampler?.stop()
        } catch (error) {
          env.warn(`obtter: falha na coleta de métricas (${error})`)
        }
      }
      const connection = new Connection({
        url: `ws://${options.host ?? 'localhost'}:${options.port ?? 8552}`,
        createSocket: env.createSocket,
        warn: env.warn,
        hello: {
          type: 'hello',
          protocol: PROTOCOL_VERSION,
          sdk: { name: 'react-native', version: SDK_VERSION },
          device: { id: session, ...env.device },
          app: { name: options.appName },
        },
        onOpenChange: (value) => {
          open = value
          update()
          if (value) pump?.open()
          else pump?.close()
        },
      })
      if (env.nativeLogs) {
        const enabled = options.nativeLogs !== false
        pump = new LogPump({
          native: enabled ? env.nativeLogs.native : null,
          reason: logsReason(enabled, env.device.platform),
          send: (message) => connection.sendLive(message),
          now: Date.now,
        })
      }
      const perf = options.performance === false ? undefined : env.performance
      let appState: { remove(): void } | undefined
      if (perf) {
        sampler = new Sampler({
          native: perf.native,
          emit: (sample) => connection.sendLive(sample),
          requestAnimationFrame: perf.requestAnimationFrame,
          cancelAnimationFrame: perf.cancelAnimationFrame,
          monotonic: perf.monotonic,
          now: Date.now,
        })
        foreground = perf.appState.currentState !== 'background'
        appState = perf.appState.addEventListener('change', (state) => {
          foreground = state !== 'background'
          update()
        })
      }
      const uninstall = install(env.XMLHttpRequest, {
        emit: (message) => connection.send(message),
        session,
        maxBodyBytes: options.maxBodyBytes ?? 2 * 1024 * 1024,
        ignoreUrls: [metroPattern(env.scriptURL), ...(options.ignoreUrls ?? [])],
        redactHeaders: options.redactHeaders ?? [],
      })
      scope[GLOBAL] = () => {
        uninstall()
        appState?.remove()
        sampler?.stop()
        pump?.dispose()
        connection.close()
      }
    } catch (error) {
      console.warn(`obtter: não foi possível conectar (${error})`)
    }
  }

  return { connect, disconnect }
}
