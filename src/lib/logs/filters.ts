import type { LogEntry, LogLevel } from './types'

/** O console.log do JS repetido no logcat. Oculto por padrão. */
export const CONSOLE_TAG = 'ReactNativeJS'

export type LevelFilter = 'all' | 'error' | 'warn' | 'info' | 'debug'

export const LEVEL_FILTERS: [LevelFilter, string][] = [
  ['all', 'Todos'],
  ['error', 'Erro'],
  ['warn', 'Aviso'],
  ['info', 'Info'],
  ['debug', 'Debug'],
]

const GROUP: Record<LogLevel, Exclude<LevelFilter, 'all'>> = {
  verbose: 'debug',
  debug: 'debug',
  info: 'info',
  warn: 'warn',
  error: 'error',
  fatal: 'error',
}

export const isConsole = (entry: Pick<LogEntry, 'tag'>) => entry.tag === CONSOLE_TAG

// As entradas nunca mudam: o texto em minúsculas é calculado uma vez por entrada.
const haystacks = new WeakMap<LogEntry, string>()
function haystack(entry: LogEntry): string {
  let text = haystacks.get(entry)
  if (text === undefined) {
    text = `${entry.tag}\n${entry.message}`.toLowerCase()
    haystacks.set(entry, text)
  }
  return text
}

export interface LogQuery {
  deviceId: string | null
  query: string
  showConsole: boolean
  level: LevelFilter
}

export interface LogView {
  /** As do dispositivo, inclusive o console.log oculto. */
  all: LogEntry[]
  consoleCount: number
  /** Quantas sobram sem o console.log oculto, antes da busca. */
  visible: number
  /** Contagem de cada chip, depois da busca e do console.log. */
  counts: Record<LevelFilter, number>
  shown: LogEntry[]
}

/** Aplica dispositivo, console.log, busca e nível, nessa ordem. */
export function viewLogs(rows: LogEntry[], filters: LogQuery): LogView {
  const query = filters.query.trim().toLowerCase()
  const all = filters.deviceId ? rows.filter((r) => r.deviceId === filters.deviceId) : rows
  const counts: Record<LevelFilter, number> = { all: 0, error: 0, warn: 0, info: 0, debug: 0 }
  const shown: LogEntry[] = []
  let consoleCount = 0
  for (const entry of all) {
    if (isConsole(entry)) {
      consoleCount++
      if (!filters.showConsole) continue
    }
    if (query && !haystack(entry).includes(query)) continue
    const group = GROUP[entry.level]
    counts.all++
    counts[group]++
    if (filters.level === 'all' || filters.level === group) shown.push(entry)
  }
  return { all, consoleCount, visible: filters.showConsole ? all.length : all.length - consoleCount, counts, shown }
}

/** A lista está em ordem de `seq`. */
export function findBySeq(rows: LogEntry[], seq: number): LogEntry | null {
  let low = 0
  let high = rows.length - 1
  while (low <= high) {
    const mid = (low + high) >> 1
    const value = rows[mid]!.seq
    if (value === seq) return rows[mid]!
    if (value < seq) low = mid + 1
    else high = mid - 1
  }
  return null
}

/** Quantas entradas vieram depois de `seq`. */
export function countAfter(rows: LogEntry[], seq: number): number {
  let count = 0
  for (let i = rows.length - 1; i >= 0 && rows[i]!.seq > seq; i--) count++
  return count
}
