<!-- Visão geral: Performance e Network ao mesmo tempo, com o detalhe da requisição ao lado. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import Note from '../shared/Note.svelte'
  import { session } from '../shared/session.svelte'
  import VirtualList from '../shared/VirtualList.svelte'
  import DetailPanel from '../network/DetailPanel.svelte'
  import { useDetail } from '../network/detail.svelte'
  import { formatDuration, splitUrl } from '../network/display'
  import { filterRows } from '../network/filters'
  import StatusLabel from '../network/StatusLabel.svelte'
  import { network } from '../network/store.svelte'
  import type { NetworkSummary } from '../network/types'
  import { LEVEL_TONE, METRICS, unavailableReason } from '../performance/labels'
  import LevelBadge from '../performance/LevelBadge.svelte'
  import { classify, formatValue, fpsMaxIn, lastWith, scaleFor, signalOf, stats, WINDOWS } from '../performance/metrics'
  import Sparkline from '../performance/Sparkline.svelte'
  import { perf } from '../performance/store.svelte'

  let { onOpen }: { onOpen: (tab: string) => void } = $props()

  let now = $state(Date.now())
  onMount(() => {
    const timer = setInterval(() => (now = Date.now()), 1000)
    return () => clearInterval(timer)
  })

  // Performance: o dispositivo escolhido; em "Todos", o primeiro conectado que envia métricas.
  const device = $derived.by(() => {
    if (session.selectedDeviceId) return session.devices.find((d) => d.id === session.selectedDeviceId) ?? null
    const has = (id: string) => !!perf.series[id]?.length
    return (
      session.devices.find((d) => d.connected && has(d.id)) ??
      session.devices.find((d) => has(d.id)) ??
      session.devices.find((d) => d.connected) ??
      null
    )
  })
  const samples = $derived(device ? (perf.series[device.id] ?? []) : [])
  const end = $derived(Math.max(now, samples.at(-1)?.at ?? 0))
  const start = $derived(end - perf.windowMs)
  const fpsMax = $derived(fpsMaxIn(samples, start))
  const signal = $derived(
    device ? signalOf(samples.at(-1), device.connected, perf.connectedSince[device.id] ?? null, end).kind : null,
  )
  const live = $derived(signal === 'live')
  const windowLabel = $derived(WINDOWS.find((w) => w.ms === perf.windowMs)?.label ?? '')

  const metrics = $derived(
    METRICS.map((info) => {
      const values = samples.filter((s) => s.at >= start && s[info.metric] !== null).map((s) => s[info.metric]!)
      const latest = lastWith(samples, info.metric)?.[info.metric] ?? null
      const summary = stats(values)
      const level = latest !== null && live ? classify(info.metric, latest, fpsMax) : null
      const format = (v: number) => formatValue(info.metric, v)
      return {
        ...info,
        level,
        value: latest === null ? '–' : format(latest),
        extreme: summary ? (info.unit === 'fps' ? `mín. ${format(summary.min)}` : `pico ${format(summary.max)}`) : '',
        scale: scaleFor(info.metric, values, fpsMax),
        unavailable: device ? unavailableReason(info.metric, samples, device.platform) : null,
      }
    }),
  )

  // Network: todas as requisições do dispositivo; a busca e os filtros ficam na aba Network.
  const rows = $derived(
    filterRows(network.rows, { deviceId: session.selectedDeviceId, query: '', methods: [], statuses: [] }),
  )
  const selected = $derived(network.rows.find((r) => r.seq === network.selectedSeq) ?? null)
  const detail = useDetail(() => (network.open ? selected : null))

  function select(seq: number) {
    network.selectedSeq = seq
    network.open = true
  }
</script>

<div class="overview">
  <div class="cards">
    <section class="card perf" aria-label="Performance">
      <h2>
        <span>Performance <small>{device ? `${device.name ?? device.id} · ` : ''}últimos {windowLabel}</small></span>
        <button class="link" onclick={() => onOpen('performance')}>Abrir</button>
      </h2>
      {#if samples.length}
        {#each metrics as m (m.metric)}
          <div class="metric">
            <span class="name">{m.title}</span>
            {#if m.unavailable}
              <span class="muted unavailable" title={m.unavailable}>indisponível</span>
            {:else}
              <Sparkline
                {samples}
                metric={m.metric}
                {start}
                {end}
                scale={m.scale}
                label="{m.title} nos últimos {windowLabel}"
                height={30}
                tone={m.level && m.level !== 'ok' ? LEVEL_TONE[m.level] : live ? 'var(--text)' : 'var(--muted)'}
              />
              <span class="value" class:stale={!live}>
                <b>{m.value}{m.unit ? ` ${m.unit}` : ''}</b>
                {#if m.level && m.level !== 'ok'}<LevelBadge level={m.level} />{:else}<small>{m.extreme}</small>{/if}
              </span>
            {/if}
          </div>
        {/each}
      {:else}
        <p class="muted empty">
          {!device
            ? 'Nenhum dispositivo conectado.'
            : signal === 'none'
              ? 'Este dispositivo não envia métricas.'
              : signal === 'disconnected'
                ? 'Dispositivo desconectado, sem métricas.'
                : 'Aguardando a primeira amostra…'}
        </p>
      {/if}
    </section>

    <section class="card net" aria-label="Network">
      <h2>
        <span>Network <small>{rows.length} requisições</small></span>
        <button class="link" onclick={() => onOpen('network')}>Abrir</button>
      </h2>
      {#if rows.length}
        <div class="mini head" aria-hidden="true"><span>Método</span><span>Status</span><span class="dur">Duração</span><span>Caminho</span></div>
        <VirtualList items={rows} rowHeight={26}>
          {#snippet row(item: NetworkSummary)}
            {@const parts = splitUrl(item.url)}
            <button class="mini" aria-pressed={item.seq === network.selectedSeq} onclick={() => select(item.seq)} title={item.url.slice(0, 500)}>
              <b class="method">{item.method}</b>
              <StatusLabel row={item} />
              <span class="dur">{item.state === 'pending' ? '···' : formatDuration(item.duration)}</span>
              <span class="url">{parts.dir}{parts.name}{parts.query}</span>
            </button>
          {/snippet}
        </VirtualList>
      {:else}
        <p class="muted empty">Aguardando requisições. No app, chame Obtter.connect() no início do arquivo de entrada.</p>
      {/if}
    </section>

    <!-- TODO(design): cartão "Native Logs" (hora, nível, tag, mensagem; erro abre a pilha), abaixo do Network.
         Plano em docs/plan/native-logs.md. -->
  </div>

  <div class="detail">
    {#if network.open && detail.current}
      <DetailPanel detail={detail.current} hero />
    {:else}
      <Note title="Nenhuma requisição aberta" text="Escolha uma requisição na lista do Network." />
    {/if}
  </div>
</div>

<style>
  .overview { flex: 1; display: grid; grid-template-columns: minmax(340px, 1fr) minmax(400px, 1.05fr); min-width: 0; min-height: 0; }
  @media (max-width: 1000px) { .overview { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); } }
  .cards { display: flex; flex-direction: column; min-width: 0; min-height: 0; border-right: 1px solid var(--line); }
  .card { --surface: var(--panel); display: flex; flex-direction: column; min-height: 0; padding: 8px 12px; }
  .card + .card { border-top: 1px solid var(--line); }
  .net { flex: 1; }
  h2 { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; margin-bottom: 4px; font-size: 12px; font-weight: 600; }
  h2 small { margin-left: 6px; font-weight: 400; }
  .link { padding: 0; font-size: 12px; color: var(--accent); background: none; border: 0; }
  @media (hover: hover) { .link:hover { text-decoration: underline; } }
  .empty { padding: 8px 0; font-size: 12px; }

  .metric { display: grid; grid-template-columns: 64px minmax(0, 1fr) 112px; gap: 12px; align-items: center; padding: 4px 0; }
  .name { font-size: 12px; color: var(--muted); }
  .unavailable { grid-column: 2 / -1; font-size: 12px; }
  .value { display: flex; flex-direction: column; align-items: flex-end; font: 11px var(--mono); font-variant-numeric: tabular-nums; }
  .value b { font-size: 13px; font-weight: 600; }
  .value.stale b { color: var(--muted); }

  .mini { display: grid; grid-template-columns: 52px 68px 64px minmax(0, 1fr); gap: 8px; align-items: center; width: 100%; height: 100%; padding: 0 8px; font: 11px var(--mono); text-align: left; background: none; border: 0; border-radius: var(--radius); }
  .mini.head { height: 22px; flex: none; font-family: var(--ui); color: var(--muted); }
  @media (hover: hover) { button.mini:hover { background: var(--raised); } }
  .mini[aria-pressed='true'] { background: var(--select); }
  .method { font-weight: 600; color: var(--muted); }
  .dur { text-align: right; font-variant-numeric: tabular-nums; }
  .url { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .detail { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .detail > :global(.note) { margin: 12px; }
</style>
