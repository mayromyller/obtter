// Conexão com o backend: dispositivos, status do servidor e distribuição dos lotes.
import { Channel, invoke } from '@tauri-apps/api/core'
import type { Device, ServerStatus } from './types'
import { logs } from '../logs/store.svelte'
import type { LogEntry } from '../logs/types'
import { network, type NetworkSummary } from '../network/store.svelte'
import { perf } from '../performance/store.svelte'
import type { PerformanceBatch } from '../performance/types'
import type { ListBatch } from './types'

interface UiBatch {
  reset: boolean
  devices: Device[] | null
  server: ServerStatus | null
  network: ListBatch<NetworkSummary> | null
  performance: PerformanceBatch | null
  logs: ListBatch<LogEntry> | null
}

class Session {
  devices = $state.raw<Device[]>([])
  server = $state.raw<ServerStatus | null>(null)
  /** `null` mostra todos os dispositivos. */
  selectedDeviceId = $state<string | null>(null)
  error = $state<string | null>(null)

  async start() {
    const channel = new Channel<UiBatch>()
    channel.onmessage = (batch) => this.apply(batch)
    try {
      await invoke('subscribe', { channel })
    } catch (error) {
      this.error = `Falha ao falar com o backend: ${error}`
    }
  }

  setLanAccess(enabled: boolean) {
    return invoke('set_lan_access', { enabled })
  }

  private apply(batch: UiBatch) {
    if (batch.devices) {
      this.devices = batch.devices
      perf.trackDevices(batch.devices)
    }
    if (batch.server) this.server = batch.server
    if (batch.network) network.apply(batch.network, batch.reset)
    if (batch.performance) perf.apply(batch.performance, batch.reset)
    if (batch.logs) logs.apply(batch.logs, batch.reset)
  }
}

export const session = new Session()
