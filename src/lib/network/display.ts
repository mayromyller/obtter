// Textos e tons para mostrar uma requisição.
import { statusBucket } from './filters'
import type { NetworkSummary } from './types'

export interface UrlParts {
  host: string
  /** Caminho até a última barra, mostrado mais apagado. */
  dir: string
  name: string
  query: string
}

export function splitUrl(url: string): UrlParts {
  try {
    const { host, pathname, search } = new URL(url)
    const cut = pathname.lastIndexOf('/') + 1
    return { host, dir: pathname.slice(0, cut), name: pathname.slice(cut), query: search }
  } catch {
    return { host: '', dir: '', name: url, query: '' }
  }
}

export function queryParams(url: string): [string, string][] {
  try {
    return [...new URL(url).searchParams]
  } catch {
    return []
  }
}

const PHRASES: Record<number, string> = {
  100: 'Continue', 101: 'Switching Protocols', 200: 'OK', 201: 'Created', 202: 'Accepted', 204: 'No Content',
  206: 'Partial Content', 301: 'Moved Permanently', 302: 'Found', 303: 'See Other', 304: 'Not Modified',
  307: 'Temporary Redirect', 308: 'Permanent Redirect', 400: 'Bad Request', 401: 'Unauthorized', 403: 'Forbidden',
  404: 'Not Found', 405: 'Method Not Allowed', 408: 'Request Timeout', 409: 'Conflict', 410: 'Gone',
  413: 'Content Too Large', 415: 'Unsupported Media Type', 422: 'Unprocessable Content', 429: 'Too Many Requests',
  500: 'Internal Server Error', 501: 'Not Implemented', 502: 'Bad Gateway', 503: 'Service Unavailable',
  504: 'Gateway Timeout',
}

type Row = Pick<NetworkSummary, 'state' | 'status' | 'failure'>

/** O resultado por extenso: "500 Internal Server Error", "Falhou por timeout". */
export function statusTitle(row: Row): string {
  if (row.state === 'pending') return 'Pendente'
  if (row.state === 'interrupted') return 'Interrompida'
  if (row.state === 'failed') {
    return row.failure === 'timeout' ? 'Falhou por timeout' : row.failure === 'abort' ? 'Cancelada' : 'Falha de rede'
  }
  if (!row.status) return 'Sem status'
  return `${row.status} ${PHRASES[row.status] ?? ''}`.trim()
}

/** Verde não aparece na lista: só o que pede atenção ganha cor. */
export type Tone = 'ok' | 'warn' | 'bad' | 'wait'

export function statusTone(row: Row): Tone {
  const bucket = statusBucket(row)
  if (bucket === '5xx' || bucket === 'falha') return 'bad'
  if (bucket === '4xx' || bucket === 'interrompida') return 'warn'
  return bucket === 'pendente' ? 'wait' : 'ok'
}

export function formatDuration(ms: number | null): string {
  if (ms === null) return ''
  return ms >= 1000 ? `${(ms / 1000).toFixed(2)} s` : `${Math.round(ms)} ms`
}
