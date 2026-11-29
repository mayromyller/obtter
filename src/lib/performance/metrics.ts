// Cálculos da aba Performance, sem dependência da interface.
import type { MetricKey, Sample } from './types'

/** Igual ao `CAPACITY` do Rust. */
export const CAPACITY = 300
/** Igual ao `GAP_MS` do Rust: sem amostra por mais tempo, o sinal foi perdido. */
export const GAP_MS = 2500
/** Conectado há mais tempo que isto sem nenhuma amostra: o app não envia métricas. */
export const FIRST_SAMPLE_MS = 4000

export const WINDOWS = [
  { label: '30 s', ms: 30_000 },
  { label: '1 min', ms: 60_000 },
  { label: '5 min', ms: 300_000 },
] as const

export type Level = 'ok' | 'warn' | 'critical'

export interface Scale {
  min: number
  max: number
}

export interface Stats {
  min: number
  avg: number
  max: number
}

const MB = 1024 * 1024

export const isFps = (metric: MetricKey) => metric === 'uiFps' || metric === 'jsFps'

/** Teto de FPS: a taxa da tela, se conhecida; senão 60, 90 ou 120 conforme o máximo visto. */
export function fpsCeiling(refreshRate: number | null | undefined, observedMax: number): number {
  if (refreshRate && refreshRate > 0) return Math.round(refreshRate)
  // Uma folga de 2 quadros: um contador de 60 Hz às vezes mostra 61.
  for (const hz of [60, 90, 120]) if (observedMax <= hz + 2) return hz
  return Math.ceil(observedMax / 30) * 30
}

/** Teto de FPS na janela que começa em `start`. */
export function fpsMaxIn(samples: Sample[], start: number): number {
  let observed = 0
  for (const s of samples) {
    if (s.at >= start) observed = Math.max(observed, s.uiFps ?? 0, s.jsFps ?? 0)
  }
  return fpsCeiling(lastWith(samples, 'refreshRate')?.refreshRate, observed)
}

export interface Limits {
  warn: number
  critical: number
  /** FPS piora para baixo; CPU, para cima. */
  below: boolean
}

/** Onde começam atenção e crítico. Memória não tem limite fixo. */
export function limits(metric: MetricKey, fpsMax: number): Limits | null {
  if (isFps(metric)) return { warn: (fpsMax * 5) / 6, critical: fpsMax / 2, below: true }
  if (metric === 'cpu') return { warn: 60, critical: 80, below: false }
  return null
}

/** Para FPS, valor baixo é ruim; para CPU, alto. Memória não tem limite fixo. */
export function classify(metric: MetricKey, value: number, fpsMax: number): Level | null {
  const limit = limits(metric, fpsMax)
  if (!limit) return null
  const past = (edge: number) => (limit.below ? value < edge : value > edge)
  return past(limit.critical) ? 'critical' : past(limit.warn) ? 'warn' : 'ok'
}

export function scaleFor(metric: MetricKey, values: number[], fpsMax: number): Scale {
  if (isFps(metric)) return { min: 0, max: fpsMax }
  const max = values.length ? Math.max(...values) : 0
  if (metric === 'cpu') return { min: 0, max: max > 100 ? Math.ceil(max / 50) * 50 : 100 }
  // Memória: a faixa observada, com pelo menos 32 MB, para variações pequenas não parecerem enormes.
  if (!values.length) return { min: 0, max: 32 * MB }
  const low = Math.min(...values)
  const span = Math.max(max - low, 32 * MB)
  const middle = (low + max) / 2
  const min = Math.max(0, middle - span * 0.6)
  return { min, max: min + span * 1.2 }
}

export function stats(values: number[]): Stats | null {
  if (!values.length) return null
  let min = Infinity
  let max = -Infinity
  let total = 0
  for (const value of values) {
    min = Math.min(min, value)
    max = Math.max(max, value)
    total += value
  }
  return { min, avg: total / values.length, max }
}

export interface ChartBox {
  start: number
  end: number
  width: number
  height: number
  scale: Scale
}

export interface Point {
  x: number
  y: number
}

export interface Geometry {
  /** Trechos com duas ou mais amostras. */
  path: string
  /** Amostras isoladas entre lacunas; desenhadas como marcadores. */
  dots: Point[]
  /** A amostra mais recente da janela, para o marcador do valor atual. */
  last: Point | null
}

/** Posição de uma amostra no gráfico, em unidades de `width` × `height`. */
export function position(at: number, value: number, box: ChartBox): Point {
  const { start, end, width, height, scale } = box
  const span = Math.max(end - start, 1)
  const range = Math.max(scale.max - scale.min, Number.EPSILON)
  const clamped = Math.min(scale.max, Math.max(scale.min, value))
  return {
    x: round(((at - start) / span) * width),
    y: round(height - ((clamped - scale.min) / range) * height),
  }
}

/** Lacunas e amostras sem o valor quebram a linha. */
export function sparkGeometry(samples: Sample[], metric: MetricKey, box: ChartBox): Geometry {
  const runs: Point[][] = []
  let run: Point[] | null = null
  for (const sample of samples) {
    const value = sample[metric]
    if (sample.at < box.start || sample.at > box.end || value === null) {
      run = null
      continue
    }
    if (!run || sample.gap) runs.push((run = []))
    run.push(position(sample.at, value, box))
  }
  const lines = runs.filter((r) => r.length > 1)
  return {
    path: lines.map((r) => 'M' + r.map((p) => `${p.x} ${p.y}`).join(' L')).join(' '),
    dots: runs.filter((r) => r.length === 1).map((r) => r[0]!),
    last: runs.at(-1)?.at(-1) ?? null,
  }
}

const round = (n: number) => Math.round(n * 10) / 10

/** Área sob cada trecho de `path` até `baseline`; as lacunas continuam vazias. */
export function areaPath(path: string, baseline: number): string {
  return path
    .split('M')
    .filter((run) => run.trim())
    .map((run) => {
      const points = run.split(' L').map((p) => p.trim().split(' '))
      return `M${run.trim()} L${points.at(-1)![0]} ${baseline} L${points[0]![0]} ${baseline} Z`
    })
    .join(' ')
}

/** A amostra mais recente que tem o campo. */
export function lastWith(samples: Sample[], field: keyof Sample): Sample | null {
  for (let i = samples.length - 1; i >= 0; i--) if (samples[i]![field] !== null) return samples[i]!
  return null
}

/** A amostra mais próxima de um instante, dentro da janela. */
export function nearest(samples: Sample[], at: number): Sample | null {
  let best: Sample | null = null
  for (const sample of samples) {
    if (!best || Math.abs(sample.at - at) < Math.abs(best.at - at)) best = sample
  }
  return best
}

export function formatValue(metric: MetricKey, value: number): string {
  if (metric === 'memory') {
    const mb = value / MB
    return mb >= 1024 ? `${(mb / 1024).toFixed(2)} GB` : `${mb.toFixed(mb >= 100 ? 0 : 1)} MB`
  }
  if (metric === 'cpu') return `${value.toFixed(value >= 10 ? 0 : 1)}%`
  return value.toFixed(value >= 10 ? 0 : 1)
}

export function formatAgo(ms: number): string {
  const seconds = Math.max(0, Math.round(ms / 1000))
  if (seconds < 60) return `${seconds} s`
  const minutes = Math.floor(seconds / 60)
  const rest = seconds % 60
  return rest ? `${minutes} min ${rest} s` : `${minutes} min`
}

export type Signal =
  | { kind: 'live' }
  /** Conectado há pouco, ainda sem amostra. */
  | { kind: 'waiting' }
  /** Conectado há algum tempo e nenhuma amostra: SDK antigo ou coleta desligada. */
  | { kind: 'none' }
  | { kind: 'stale'; since: number }
  | { kind: 'disconnected' }

/** `connectedSince`: quando a interface viu o dispositivo conectar. */
export function signalOf(last: Sample | undefined, connected: boolean, connectedSince: number | null, now: number): Signal {
  if (!connected) return { kind: 'disconnected' }
  if (last && now - last.at <= GAP_MS) return { kind: 'live' }
  if (connectedSince !== null && now - connectedSince <= FIRST_SAMPLE_MS) return { kind: 'waiting' }
  return last ? { kind: 'stale', since: last.at } : { kind: 'none' }
}
