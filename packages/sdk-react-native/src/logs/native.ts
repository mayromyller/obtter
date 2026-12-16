import type { NativeLogsModule } from './pump'

/** Nome registrado pelo módulo Kotlin em `android/`. */
export const NATIVE_LOGS_MODULE = 'ObtterLogs'

interface RawModule {
  start?: () => Promise<unknown>
  stop?: () => void
  drain?: () => Promise<{ lines?: unknown; dropped?: unknown } | null>
  readCrashes?: () => Promise<{ lines?: unknown } | null>
}

const strings = (value: unknown): string[] =>
  Array.isArray(value) ? value.filter((line): line is string => typeof line === 'string') : []

/** O módulo só existe no Android, depois de o app ser recompilado com o SDK. */
export function nativeLogsModule(module: unknown): NativeLogsModule | null {
  const raw = module as RawModule | null | undefined
  if (!raw || typeof raw.start !== 'function' || typeof raw.drain !== 'function') return null
  return {
    start: async () => {
      await raw.start!()
    },
    stop: () => raw.stop?.(),
    drain: async () => {
      const result = await raw.drain!()
      return { lines: strings(result?.lines), dropped: Number(result?.dropped) || 0 }
    },
    readCrashes: async () => {
      if (typeof raw.readCrashes !== 'function') return { lines: [] }
      const result = await raw.readCrashes()
      return { lines: strings(result?.lines) }
    },
  }
}
