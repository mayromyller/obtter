export interface Device {
  id: string
  name: string | null
  platform: string | null
  osVersion: string | null
  appName: string | null
  /** Nome e versão do SDK que conectou. */
  sdk: string | null
  connected: boolean
  /** Eventos que o SDK descartou por falta de conexão. */
  dropped: number
  /** Captura de logs nativos nesta sessão. `null`: SDK anterior à 0.3.0. */
  nativeLogs: { capturing: boolean; reason: string | null } | null
  /** Linhas de log que o buffer nativo do SDK descartou. */
  logsDropped: number
}

export interface ServerStatus {
  port: number
  lanAccess: boolean
  listening: boolean
  error: string | null
  addresses: string[]
  warning: string | null
}

export interface ListBatch<T> {
  upserted: T[]
  removed: number[]
}
