<!-- Gráfico grande da métrica escolhida nos cartões: eixo, linha de atenção e mín./média/máx. -->
<script lang="ts">
  import Note from '../shared/Note.svelte'
  import { formatAgo, formatValue, limits, scaleFor, stats } from './metrics'
  import Sparkline from './Sparkline.svelte'
  import type { MetricKey, Sample } from './types'

  const HEIGHT = 200

  let {
    metric,
    title,
    unit,
    note,
    samples,
    start,
    end,
    fpsMax,
    unavailable,
  }: {
    metric: MetricKey
    title: string
    unit: string
    /** O que o número mede. */
    note: string
    samples: Sample[]
    start: number
    end: number
    fpsMax: number
    unavailable: string | null
  } = $props()

  let hovered = $state.raw<Sample | null>(null)

  const values = $derived(
    samples.filter((s) => s.at >= start && s.at <= end && s[metric] !== null).map((s) => s[metric]!),
  )
  const summary = $derived(stats(values))
  const scale = $derived(scaleFor(metric, values, fpsMax))
  const format = (v: number) => formatValue(metric, v)
  // No eixo, FPS e CPU em números redondos; a memória já vem arredondada.
  const axis = (v: number) => (metric === 'memory' ? format(v) : `${Math.round(v)}${metric === 'cpu' ? '%' : ''}`)
  const withUnit = (text: string) => (unit ? `${text} ${unit}` : text)
  const span = $derived(Math.max(scale.max - scale.min, Number.EPSILON))

  const grid = $derived(
    [1, 0.75, 0.5, 0.25, 0].map((f) => ({ top: `${(1 - f) * 100}%`, label: axis(scale.min + span * f) })),
  )
  const threshold = $derived.by(() => {
    const limit = limits(metric, fpsMax)
    if (!limit || limit.warn < scale.min || limit.warn > scale.max) return null
    return {
      top: `${(1 - (limit.warn - scale.min) / span) * 100}%`,
      label: withUnit(`atenção ${limit.below ? 'abaixo de' : 'acima de'} ${format(limit.warn)}`),
    }
  })
  const ticks = $derived(
    [0, 0.25, 0.5, 0.75, 1].map((t) => {
      const ago = (end - start) * (1 - t)
      return { left: `${t * 100}%`, label: ago < 500 ? 'agora' : `-${formatAgo(ago)}` }
    }),
  )
  const label = $derived(
    summary
      ? `${title}: mínimo ${format(summary.min)}, média ${format(summary.avg)}, máximo ${format(summary.max)} ${unit}`
      : `${title}: sem amostras na janela`,
  )
</script>

<section class="chart" aria-label="Gráfico de {title}">
  <div class="head">
    <h3>{title}{unit ? ` (${unit})` : ''}</h3>
    <span class="note">{note}</span>
    <span class="spacer"></span>
    {#if unavailable}
      <!-- Sem valores, não há resumo. -->
    {:else if hovered && hovered[metric] !== null}
      <span class="stats" role="status"><b>{withUnit(format(hovered[metric]!))}</b> há {formatAgo(end - hovered.at)}</span>
    {:else if summary}
      <span class="stats">
        <span>mín. <b>{format(summary.min)}</b></span>
        <span>média <b>{format(summary.avg)}</b></span>
        <span>máx. <b>{format(summary.max)}</b></span>
      </span>
    {:else}
      <span class="stats">sem amostras na janela</span>
    {/if}
  </div>

  {#if unavailable}
    <Note title="{title} indisponível" text={unavailable} />
  {:else}
    <div class="plot" style:height="{HEIGHT}px">
      {#each grid as line (line.top)}
        <div class="grid" style:top={line.top} aria-hidden="true"><span>{line.label}</span></div>
      {/each}
      {#if threshold}
        <div class="threshold" style:top={threshold.top} aria-hidden="true"><span>{threshold.label}</span></div>
      {/if}
      <Sparkline {samples} {metric} {start} {end} {scale} {label} height={HEIGHT} fill bind:hovered />
      <!-- TODO(design): marcas verticais dos eventos (lista "Eventos" do design), quando houver fonte de dados. -->
    </div>
    <div class="ticks" aria-hidden="true">
      {#each ticks as tick (tick.left)}<span style:left={tick.left}>{tick.label}</span>{/each}
    </div>
  {/if}
</section>

<style>
  .chart { padding: 12px 16px; background: var(--bg); border: 1px solid var(--line); border-radius: 8px; }
  .head { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 12px; }
  h3 { font-size: 13px; font-weight: 600; }
  .note, .stats { font-size: 12px; color: var(--muted); }
  .stats { display: flex; gap: 12px; }
  .stats b { font: 600 12px var(--mono); color: var(--text); }
  .plot { position: relative; margin: 14px 0 0 56px; }
  .grid, .threshold { position: absolute; left: 0; right: 0; border-top: 1px solid var(--line); pointer-events: none; }
  .grid span { position: absolute; left: -56px; top: -9px; width: 48px; text-align: right; font: 11px var(--mono); color: var(--muted); white-space: nowrap; }
  .threshold { z-index: 2; border-top: 1px dashed var(--warn); }
  .threshold span { position: absolute; right: 0; transform: translateY(-120%); padding: 0 4px; font-size: 11px; color: var(--warn); background: var(--bg); }
  .ticks { position: relative; height: 16px; margin: 6px 0 0 56px; font: 11px var(--mono); color: var(--muted); }
  .ticks span { position: absolute; white-space: nowrap; transform: translateX(-50%); }
  .ticks span:first-child { transform: none; }
  .ticks span:last-child { transform: translateX(-100%); }
</style>
