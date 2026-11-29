<script lang="ts">
  import type { Device } from '../shared/types'
  import { METRICS, metricNote, unavailableReason } from './labels'
  import MetricCard from './MetricCard.svelte'
  import MetricChart from './MetricChart.svelte'
  import { formatAgo, fpsMaxIn, lastWith, signalOf } from './metrics'
  import { perf } from './store.svelte'
  import type { Sample } from './types'

  let {
    device,
    samples,
    now,
    windowMs,
    connectedSince,
  }: {
    device: Device
    samples: Sample[]
    now: number
    windowMs: number
    connectedSince: number | null
  } = $props()

  const start = $derived(now - windowMs)
  const signal = $derived(signalOf(samples.at(-1), device.connected, connectedSince, now))
  const fpsMax = $derived(fpsMaxIn(samples, start))
  const refreshRate = $derived(lastWith(samples, 'refreshRate')?.refreshRate ?? null)
  const chosen = $derived(METRICS.find((m) => m.metric === perf.metric) ?? METRICS[0]!)

  const name = $derived(
    [device.name ?? device.id, device.platform && `(${device.platform})`, device.appName && `· ${device.appName}`]
      .filter(Boolean)
      .join(' '),
  )
  const status = $derived(
    signal.kind === 'live'
      ? { tone: 'ok', text: 'Ao vivo' }
      : signal.kind === 'stale'
        ? { tone: 'warn', text: `Sem amostras há ${formatAgo(now - signal.since)} (app em segundo plano ou thread JS ocupada)` }
        : signal.kind === 'disconnected'
          ? { tone: 'off', text: `Desconectado${samples.length ? '. Mostrando o histórico.' : ''}` }
          : { tone: 'off', text: 'Conectado' },
  )
</script>

<section class="device" aria-label="Performance de {name}">
  <header>
    <span class="signal {status.tone}" role="status">
      <svg viewBox="0 0 8 8" aria-hidden="true"><circle cx="4" cy="4" r="3.5" /></svg>{status.text}
    </span>
    <h2>{name}</h2>
  </header>

  {#if samples.length}
    <div class="cards">
      {#each METRICS as info (info.metric)}
        <MetricCard
          {...info}
          {samples}
          {start}
          end={now}
          {fpsMax}
          live={signal.kind === 'live'}
          unavailable={unavailableReason(info.metric, samples, device.platform)}
          selected={perf.metric === info.metric}
          onSelect={() => (perf.metric = info.metric)}
        />
      {/each}
    </div>
    <MetricChart
      {...chosen}
      note={metricNote(chosen.metric, refreshRate)}
      {samples}
      {start}
      end={now}
      {fpsMax}
      unavailable={unavailableReason(chosen.metric, samples, device.platform)}
    />
    <!-- TODO(design): abaixo do gráfico, "Eventos" (frames perdidos, GC, JS bloqueada) e "Componentes lentos"
         (renders, média, pior), lado a lado. O SDK ainda não envia esses dados. -->
  {:else if signal.kind === 'waiting'}
    <p class="muted empty">Aguardando a primeira amostra…</p>
  {:else if signal.kind === 'none'}
    <div class="empty">
      <p>Este dispositivo não envia métricas.</p>
      <p class="muted">
        Use o obtter-react-native 0.2.0 ou mais novo e não passe <code>performance: false</code> ao
        <code>Obtter.connect()</code>.
      </p>
    </div>
  {/if}
</section>

<style>
  .device { display: flex; flex-direction: column; gap: 16px; }
  header { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 10px; }
  h2 { font-size: 13px; font-weight: 600; }
  .signal { display: inline-flex; align-items: center; gap: 6px; font-size: 12px; color: var(--muted); }
  .signal svg { width: 8px; height: 8px; fill: var(--muted); }
  .signal.ok svg { fill: var(--ok); }
  .signal.warn { color: var(--warn); }
  .signal.warn svg { fill: var(--warn); }
  .cards { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 12px; }
  @media (max-width: 1000px) { .cards { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  .empty p { margin-bottom: 4px; }
  code { font: 12px var(--mono); }
</style>
