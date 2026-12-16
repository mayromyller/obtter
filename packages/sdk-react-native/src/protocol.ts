// Protocolo obtter, versão 1: um objeto JSON por frame de texto.
// Os exemplos em `protocol/fixtures/` são testados pelo SDK e pelo desktop.

export const PROTOCOL_VERSION = 1

/** O desktop fecha a conexão com este código quando não entende a versão. */
export const CLOSE_UNSUPPORTED_VERSION = 4001

export type Header = [name: string, value: string]

export type FormField =
  | { name: string; value: string }
  /** De arquivos vão só os dados que o identificam, nunca o conteúdo. */
  | { name: string; fileName: string; contentType?: string }

export type Body =
  | { kind: 'text'; text: string; size: number; truncated: boolean }
  | { kind: 'form'; fields: FormField[]; truncated: boolean }
  | { kind: 'binary'; contentType?: string; size?: number }
  | { kind: 'unreadable'; reason: string }

export type FailureReason = 'network' | 'timeout' | 'abort'

export interface Hello {
  type: 'hello'
  protocol: number
  sdk: { name: string; version: string }
  /** `id` muda a cada carregamento do app. */
  device: { id: string; name: string; platform: string; osVersion: string }
  app: { name: string }
}

interface RequestRef {
  /** Único entre carregamentos do app. */
  id: string
  /** Relógio do aparelho, em ms. */
  time: number
  method: string
  url: string
}

export interface NetworkRequest extends RequestRef {
  type: 'network.request'
  headers: Header[]
  body?: Body
}

export interface NetworkResponse extends RequestRef {
  type: 'network.response'
  duration: number
  status: number
  headers: Header[]
  body?: Body
}

export interface NetworkError extends RequestRef {
  type: 'network.error'
  duration: number
  reason: FailureReason
}

/**
 * Métricas de uma janela de cerca de 1 s. Campo ausente: indisponível na plataforma.
 * Só é enviada com a conexão aberta; nunca entra na fila.
 */
export interface PerformanceSample {
  type: 'performance.sample'
  /** Relógio do aparelho no fim da janela, em ms. */
  time: number
  /** Duração real da janela, em ms. Maior que 1000 quando a thread JS travou. */
  interval: number
  /** Chamadas de `requestAnimationFrame` por segundo. */
  jsFps?: number
  /** Quadros por segundo da thread principal. */
  uiFps?: number
  /** Taxa de atualização da tela, em Hz. */
  refreshRate?: number
  /** Memória residente do processo (RSS), em bytes. */
  memory?: number
  /** Tempo de CPU do processo sobre o tempo decorrido; 100 é um núcleo. */
  cpu?: number
}

export type LogLevel = 'verbose' | 'debug' | 'info' | 'warn' | 'error' | 'fatal'

/** Uma entrada do logcat. Linhas seguidas com o mesmo cabeçalho viram uma só (pilhas). */
export interface LogEntry {
  /** Relógio do aparelho quando o log foi escrito, em ms, com fração. */
  time: number
  level: LogLevel
  tag: string
  message: string
  pid?: number
  tid?: number
  /** A mensagem passou do limite e foi cortada. */
  truncated?: boolean
  /** Veio do buffer de crash: escrita pelo processo anterior do app, que caiu. */
  previousRun?: boolean
}

/** Logs nativos do app. Só é enviado com a conexão aberta; nunca entra na fila. */
export interface NativeLogs {
  type: 'native.logs'
  entries: LogEntry[]
  /** Linhas descartadas pelo buffer nativo desde o lote anterior. */
  dropped: number
}

/**
 * Enviado a cada abertura da conexão, logo depois do `hello`.
 * Um SDK que nunca envia este evento não captura logs nativos (versão antiga).
 */
export interface NativeLogsStatus {
  type: 'native.logs.status'
  capturing: boolean
  /** Por que não captura. */
  reason?: string
}

/** Eventos descartados pela fila enquanto não havia conexão. */
export interface Dropped {
  type: 'dropped'
  count: number
}

export type NetworkMessage = NetworkRequest | NetworkResponse | NetworkError
export type Message = Hello | NetworkMessage | PerformanceSample | NativeLogs | NativeLogsStatus | Dropped
