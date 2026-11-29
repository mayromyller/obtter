import { invoke } from '@tauri-apps/api/core'
import type { Device } from '../shared/types'
import { CAPACITY } from './metrics'
import type { MetricKey, PerformanceBatch, Sample } from './types'

/** Aplica um lote às séries por dispositivo, devolvendo um novo objeto se algo mudou. */
export function applyPerformanceBatch(
  series: Record<string, Sample[]>,
  batch: PerformanceBatch,
  reset: boolean,
): Record<string, Sample[]> {
  const next = reset ? {} : { ...series }
  for (const id of batch.cleared) delete next[id]
  for (const { deviceId, samples } of batch.appended) {
    next[deviceId] = [...(next[deviceId] ?? []), ...samples].slice(-CAPACITY)
  }
  return next
}

class PerformanceStore {
  series = $state.raw<Record<string, Sample[]>>({})
  windowMs = $state(60_000)
  /** A métrica do gráfico grande. */
  metric = $state<MetricKey>('jsFps')
  /** Quando a interface viu cada dispositivo conectar, para saber há quanto tempo espera amostras. */
  connectedSince = $state.raw<Record<string, number>>({})

  apply(batch: PerformanceBatch, reset: boolean) {
    this.series = applyPerformanceBatch(this.series, batch, reset)
  }

  trackDevices(devices: Device[]) {
    const now = Date.now()
    const next: Record<string, number> = {}
    for (const device of devices) {
      if (device.connected) next[device.id] = this.connectedSince[device.id] ?? now
    }
    this.connectedSince = next
  }

  clear(deviceId: string | null) {
    return invoke('clear_performance', { deviceId })
  }
}

export const perf = new PerformanceStore()
