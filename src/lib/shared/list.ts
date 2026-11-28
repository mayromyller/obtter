import type { ListBatch } from './types'

/** Aplica um lote a uma lista ordenada por `seq`, devolvendo uma nova lista. */
export function applyListBatch<T extends { seq: number }>(items: T[], batch: ListBatch<T>, reset: boolean): T[] {
  const removed = new Set(batch.removed)
  const pending = new Map(batch.upserted.map((item) => [item.seq, item]))
  const next: T[] = []
  for (const item of reset ? [] : items) {
    if (removed.has(item.seq)) continue
    next.push(pending.get(item.seq) ?? item)
    pending.delete(item.seq)
  }
  if (pending.size === 0) return next
  for (const item of pending.values()) next.push(item)
  return next.sort((a, b) => a.seq - b.seq)
}
