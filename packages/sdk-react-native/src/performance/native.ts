import type { NativePerformance, NativeReading } from './sampler'

/** Nome registrado pelo módulo Kotlin em `android/`. */
export const NATIVE_MODULE = 'ObtterPerformance'

interface RawModule {
  start?: () => void
  stop?: () => void
  read?: () => Promise<NativeReading>
}

/** O módulo só existe no Android, depois de o app ser recompilado com o SDK. */
export function nativePerformance(module: unknown): NativePerformance | null {
  const raw = module as RawModule | null | undefined
  if (!raw || typeof raw.read !== 'function' || typeof raw.start !== 'function') return null
  return {
    start: () => raw.start!(),
    stop: () => raw.stop?.(),
    read: () => raw.read!(),
  }
}
