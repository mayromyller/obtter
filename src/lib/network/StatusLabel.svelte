<script lang="ts">
  import { statusTitle, statusTone } from './display'
  import { statusBucket } from './filters'
  import type { NetworkSummary } from './types'

  let { row }: { row: NetworkSummary } = $props()
  const bucket = $derived(statusBucket(row))
  const reasons = { network: 'falha', timeout: 'timeout', abort: 'cancelada' }
  const text = $derived(
    row.state === 'completed'
      ? String(row.status)
      : row.state === 'pending'
        ? '···'
        : row.state === 'failed'
          ? reasons[row.failure ?? 'network']
          : bucket,
  )
</script>

<span class="status {statusTone(row)}" title={statusTitle(row)}>{text}</span>

<style>
  .status { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font: 500 11px var(--mono); color: var(--muted); }
  .warn { color: var(--warn); font-weight: 600; }
  .bad { color: var(--bad); font-weight: 600; }
</style>
