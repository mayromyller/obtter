import type { NetworkSummary } from './types'

const KNOWN_METHODS = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD']
export const METHOD_OPTIONS = [...KNOWN_METHODS, 'outros'] as const
export const STATUS_OPTIONS = ['2xx', '3xx', '4xx', '5xx', 'pendente', 'falha', 'interrompida'] as const

export interface Filters {
  deviceId: string | null
  query: string
  methods: string[]
  statuses: string[]
}

export function statusBucket(row: Pick<NetworkSummary, 'state' | 'status'>): string {
  if (row.state === 'pending') return 'pendente'
  if (row.state === 'interrupted') return 'interrompida'
  if (row.state === 'failed' || !row.status) return 'falha'
  return `${Math.floor(row.status / 100)}xx`
}

export function methodBucket(method: string): string {
  const upper = method.toUpperCase()
  return KNOWN_METHODS.includes(upper) ? upper : 'outros'
}

export function filterRows(rows: NetworkSummary[], filters: Filters): NetworkSummary[] {
  const query = filters.query.trim().toLowerCase()
  return rows.filter(
    (row) =>
      (!filters.deviceId || row.deviceId === filters.deviceId) &&
      (!filters.methods.length || filters.methods.includes(methodBucket(row.method))) &&
      (!filters.statuses.length || filters.statuses.includes(statusBucket(row))) &&
      (!query || row.url.toLowerCase().includes(query)),
  )
}
