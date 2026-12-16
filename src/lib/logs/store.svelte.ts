import { invoke } from '@tauri-apps/api/core'
import { applyListBatch } from '../shared/list'
import { readPref, writePref } from '../shared/prefs'
import type { ListBatch } from '../shared/types'
import type { LevelFilter } from './filters'
import type { LogEntry } from './types'

const CONSOLE_PREF = 'obtter.logs.console'

class LogsStore {
  rows = $state.raw<LogEntry[]>([])
  // Filtros e seleção ficam aqui para sobreviver à troca de aba.
  query = $state('')
  level = $state<LevelFilter>('all')
  /** Linhas ReactNativeJS (o console.log do JS) ficam ocultas por padrão. */
  showConsole = $state(readPref(CONSOLE_PREF) === 'show')
  selectedSeq = $state<number | null>(null)
  open = $state(false)

  apply(batch: ListBatch<LogEntry>, reset: boolean) {
    this.rows = applyListBatch(this.rows, batch, reset)
  }

  setShowConsole(show: boolean) {
    this.showConsole = show
    writePref(CONSOLE_PREF, show ? 'show' : 'hide')
  }

  clear(deviceId: string | null) {
    return invoke('clear_logs', { deviceId })
  }
}

export const logs = new LogsStore()
