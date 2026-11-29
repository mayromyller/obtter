<!-- Cartão de uma métrica. Clicar nele leva a métrica para o gráfico grande. -->
<script lang="ts">
  import { LEVEL_TONE } from './labels'
  import LevelBadge from './LevelBadge.svelte'
  import { classify, formatAgo, formatValue, lastWith, scaleFor, stats } from './metrics'
  import Sparkline from './Sparkline.svelte'
  import type { MetricKey, Sample } from './types'

  let {
    metric,
    title,
    unit,
    samples,
    start,
    end,
    fpsMax,
    live,
    unavailable,
    selected,
    onSelect,
  }: {
    metric: MetricKey
    title: string
    unit: string
    /** A série inteira do dispositivo; o cartão recorta a janela. */
    samples: Sample[]
    start: number
    end: number
    fpsMax: number
    /** Há amostras recentes; sem isso o valor atual não recebe estado. */
    live: boolean
    /** Texto quando a métrica não existe no dispositivo. */
    unavailable: string | null
    selected: boolean
    onSelect: () => void
  } = $props()

  let hovered = $state.raw<Sample | null>(null)

  const values = $derived(
    samples.filter((s) => s.at >= start && s.at <= end && s[metric] !== null).map((s) => s[metric]!),
  )
  const latest = $derived(lastWith(samples, metric))
  const summary = $derived(stats(values))
  const scale = $derived(scaleFor(metric, values, fpsMax))
  const shown = $derived(hovered ?? latest)
  const value = $derived(shown?.[metric] ?? null)
  const level = $derived(value !== null && (live || hovered) ? classify(metric, value, fpsMax) : null)
  const format = (v: number) => formatValue(metric, v)
  // Número grande e unidade pequena, como no design: "278" + "MB", "7" + "%".
  const reading = $derived.by(() => {
    if (value === null) return { number: '–', unit }
    const text = format(value)
    const match = /^(-?[\d.]+)\s*(.*)$/.exec(text)
    return match ? { number: match[1]!, unit: match[2] || unit } : { number: text, unit }
  })
  // FPS importa pelo pior momento; RAM e CPU, pelo pico.
  const extreme = $derived(
    summary ? (unit === 'fps' ? `mín. ${format(summary.min)}` : `pico ${format(summary.max)}`) : 'sem amostras na janela',
  )
  const chartLabel = $derived(
    summary
      ? `${title}: mínimo ${format(summary.min)}, média ${format(summary.avg)}, máximo ${format(summary.max)} ${unit}`
      : `${title}: sem amostras na janela`,
  )
</script>

<section class="card" class:selected aria-label={title}>
  <header>
    <button class="pick" aria-pressed={selected} onclick={onSelect} title="Mostrar no gráfico">{title}</button>
    {#if level}<LevelBadge {level} />{/if}
  </header>

  {#if unavailable}
    <p class="value muted">indisponível</p>
    <p class="note">{unavailable}</p>
  {:else}
    <p class="value" class:stale={!live && !hovered} style:color={level ? LEVEL_TONE[level] : null}>
      {reading.number}<small>{reading.unit}</small>
      <span class="aside">{hovered ? `há ${formatAgo(end - hovered.at)}` : extreme}</span>
    </p>
    <Sparkline {samples} {metric} {start} {end} {scale} label={chartLabel} height={36} tone={level ? LEVEL_TONE[level] : 'var(--muted)'} onclick={onSelect} bind:hovered />
  {/if}
</section>

<style>
  .card { --surface: var(--bg); position: relative; display: flex; flex-direction: column; gap: 6px; min-width: 0; padding: 12px; background: var(--surface); border: 1px solid var(--line); border-radius: 8px; }
  .card.selected { --surface: var(--select); border-color: var(--accent); }
  header { display: flex; justify-content: space-between; align-items: center; gap: 8px; min-height: 18px; }
  /* O botão cobre o cartão; o gráfico fica por cima para manter a mira. */
  .pick { padding: 0; font-size: 12px; color: var(--muted); text-align: left; background: none; border: 0; }
  .pick::after { content: ''; position: absolute; inset: 0; border-radius: 8px; }
  .pick:focus-visible { outline: none; }
  .pick:focus-visible::after { outline: 2px solid var(--accent); outline-offset: -2px; }
  .value { display: flex; align-items: baseline; gap: 4px; font: 600 24px/1.2 var(--mono); font-variant-numeric: tabular-nums; }
  .value.stale { color: var(--muted) !important; }
  .value small { font-size: 12px; font-weight: 400; }
  .aside { margin-left: auto; font: 12px var(--ui); color: var(--muted); white-space: nowrap; }
  .note { font-size: 11px; color: var(--muted); }
</style>
