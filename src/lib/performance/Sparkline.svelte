<script lang="ts">
  import { areaPath, formatAgo, formatValue, nearest, position, sparkGeometry, type Scale } from './metrics'
  import type { MetricKey, Sample } from './types'

  const W = 300
  const H = 48

  let {
    samples,
    metric,
    start,
    end,
    scale,
    label,
    height = 48,
    tone = 'var(--accent)',
    fill = false,
    onclick,
    hovered = $bindable(null),
  }: {
    samples: Sample[]
    metric: MetricKey
    start: number
    end: number
    scale: Scale
    label: string
    /** Altura em px; a largura acompanha o contêiner. */
    height?: number
    /** Cor da linha e dos pontos. */
    tone?: string
    /** Pinta a área sob a linha (gráfico grande). */
    fill?: boolean
    /** No cartão, clicar no gráfico também escolhe a métrica. */
    onclick?: () => void
    hovered?: Sample | null
  } = $props()

  const box = $derived({ start, end, width: W, height: H, scale })
  const withValue = $derived(samples.filter((s) => s[metric] !== null && s.at >= start && s.at <= end))
  const geometry = $derived(sparkGeometry(samples, metric, box))
  const area = $derived(fill && geometry.path ? areaPath(geometry.path, H) : '')
  const marker = $derived(hovered && hovered[metric] !== null ? position(hovered.at, hovered[metric]!, box) : null)

  const index = $derived(hovered ? withValue.indexOf(hovered) : withValue.length - 1)
  const valueText = $derived(
    hovered && hovered[metric] !== null
      ? `${formatValue(metric, hovered[metric]!)} há ${formatAgo(end - hovered.at)}`
      : 'valor atual',
  )

  const pct = (value: number, total: number) => `${(value / total) * 100}%`

  function onPointer(event: PointerEvent) {
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
    const fraction = (event.clientX - rect.left) / rect.width
    hovered = nearest(withValue, start + fraction * (end - start))
  }

  // Teclado: ← e → percorrem as amostras; Esc volta ao valor atual.
  function onKeydown(event: KeyboardEvent) {
    if (!withValue.length) return
    // Sem seleção, a posição é logo depois da última amostra.
    const current = hovered ? withValue.indexOf(hovered) : withValue.length
    if (event.key === 'ArrowLeft') hovered = withValue[Math.max(0, current - 1)]!
    else if (event.key === 'ArrowRight') hovered = current + 1 < withValue.length ? withValue[current + 1]! : null
    else if (event.key === 'Escape') hovered = null
    else return
    event.preventDefault()
  }
</script>

<!-- Um controle deslizante: ← e → percorrem as amostras, como o cursor faz. -->
<div
  class="chart"
  style:height="{height}px"
  style:--tone={tone}
  role="slider"
  aria-label={label}
  aria-valuemin={0}
  aria-valuemax={Math.max(0, withValue.length - 1)}
  aria-valuenow={Math.max(0, index)}
  aria-valuetext={valueText}
  tabindex="0"
  onpointermove={onPointer}
  onpointerleave={() => (hovered = null)}
  onkeydown={onKeydown}
  onblur={() => (hovered = null)}
  {onclick}
>
  <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none" aria-hidden="true">
    <line class="base" x1="0" y1={H} x2={W} y2={H} />
    {#if area}<path class="area" d={area} />{/if}
    {#if geometry.path}<path class="line" d={geometry.path} />{/if}
  </svg>
  {#each geometry.dots as dot, i (i)}
    <span class="dot" style:left={pct(dot.x, W)} style:top={pct(dot.y, H)}></span>
  {/each}
  {#if marker}
    <span class="cross" style:left={pct(marker.x, W)}></span>
    <span class="dot ring" style:left={pct(marker.x, W)} style:top={pct(marker.y, H)}></span>
  {:else if geometry.last}
    <span class="dot ring" style:left={pct(geometry.last.x, W)} style:top={pct(geometry.last.y, H)}></span>
  {/if}
</div>

<style>
  .chart { position: relative; z-index: 1; cursor: crosshair; touch-action: none; }
  .chart:focus-visible { outline-offset: 3px; }
  svg { display: block; width: 100%; height: 100%; overflow: visible; }
  .base { stroke: var(--line); stroke-width: 1; vector-effect: non-scaling-stroke; }
  .area { fill: var(--tone); fill-opacity: 0.12; stroke: none; }
  .line { fill: none; stroke: var(--tone); stroke-width: 2; stroke-linejoin: round; stroke-linecap: round; vector-effect: non-scaling-stroke; }
  .dot { position: absolute; width: 8px; height: 8px; margin: -4px 0 0 -4px; border-radius: 50%; background: var(--tone); pointer-events: none; }
  /* O anel tem a cor do fundo de quem contém o gráfico (`--surface`). */
  .ring { box-shadow: 0 0 0 2px var(--surface, var(--bg)); }
  .cross { position: absolute; top: 0; bottom: 0; width: 1px; margin-left: -0.5px; background: var(--muted); pointer-events: none; }
</style>
