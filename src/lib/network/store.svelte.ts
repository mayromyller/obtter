import { invoke } from '@tauri-apps/api/core'
import { applyListBatch } from '../shared/list'
import type { ListBatch } from '../shared/types'
import type { NetworkDetail, NetworkSummary } from './types'

export type { NetworkSummary }
export type RequestTab = 'params' | 'headers' | 'body'
export type ResponseTab = 'body' | 'headers'

class NetworkStore {
  rows = $state.raw<NetworkSummary[]>([])
  // Filtros ficam aqui para sobreviver à troca de aba.
  query = $state('')
  methods = $state.raw<string[]>([])
  statuses = $state.raw<string[]>([])
  /** Seleção e abas do detalhe, compartilhadas entre Overview e Network. */
  selectedSeq = $state<number | null>(null)
  open = $state(false)
  requestTab = $state<RequestTab>('headers')
  responseTab = $state<ResponseTab>('body')

  apply(batch: ListBatch<NetworkSummary>, reset: boolean) {
    this.rows = applyListBatch(this.rows, batch, reset)
  }

  detail(seq: number) {
    return invoke<NetworkDetail | null>('get_detail', { seq })
  }

  clear(deviceId: string | null) {
    return invoke('clear_network', { deviceId })
  }
}

export const network = new NetworkStore()
