import type { ListBatch } from './types'

/** Aplica um lote a uma lista ordenada por `seq`, devolvendo uma nova lista. */
export function applyListBatch<T extends { seq: number }>(items: T[], batch: ListBatch<T>, reset: boolean): T[] {
  const base = reset ? [] : items
  const removed = new Set(batch.removed)
  // Caso comum dos logs: só entradas novas no fim, e talvez as mais antigas saindo.
  if (appendsAfter(batch.upserted, base.length ? base[base.length - 1]!.seq : -Infinity)) {
    const next = removed.size ? base.filter((item) => !removed.has(item.seq)) : base.slice()
    for (const item of batch.upserted) next.push(item)
    return next
  }
  const pending = new Map(batch.upserted.map((item) => [item.seq, item]))
  const next: T[] = []
  for (const item of base) {
    if (removed.has(item.seq)) continue
    next.push(pending.get(item.seq) ?? item)
    pending.delete(item.seq)
  }
  if (pending.size === 0) return next
  for (const item of pending.values()) next.push(item)
  return next.sort((a, b) => a.seq - b.seq)
}

function appendsAfter(items: { seq: number }[], last: number): boolean {
  for (const item of items) {
    if (item.seq <= last) return false
    last = item.seq
  }
  return true
}
