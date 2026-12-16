export type LogLevel = 'verbose' | 'debug' | 'info' | 'warn' | 'error' | 'fatal'

export interface LogEntry {
  seq: number
  deviceId: string
  /** Relógio do aparelho quando o log foi escrito, em ms, com fração (µs). */
  time: number
  level: LogLevel
  tag: string
  /** Pode ter várias linhas: as pilhas chegam agrupadas numa entrada. */
  message: string
  pid: number | null
  tid: number | null
  /** A mensagem passou de 32 KB e foi cortada. */
  truncated: boolean
  /** Do buffer de crash: escrita pelo processo anterior do app, que caiu. */
  previousRun: boolean
}
