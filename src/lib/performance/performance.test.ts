import { describe, expect, it } from 'vitest'
import {
  classify, fpsCeiling, scaleFor, signalOf, sparkGeometry, stats, formatValue, CAPACITY, type ChartBox,
} from './metrics'
import { applyPerformanceBatch } from './store.svelte'
import type { Sample } from './types'

const sample = (at: number, extra: Partial<Sample> = {}): Sample => ({
  at, time: at, interval: 1000, gap: false, uiFps: 60, jsFps: 60, refreshRate: 60,
  memory: 200 * 1024 * 1024, cpu: 10, ...extra,
})
const box = (extra: Partial<ChartBox> = {}): ChartBox => ({
  start: 0, end: 10_000, width: 100, height: 10, scale: { min: 0, max: 60 }, ...extra,
})

describe('limites', () => {
  it('FPS baixo é ruim; 60 é bom e 20 é crítico em 60 Hz', () => {
    expect(classify('uiFps', 60, 60)).toBe('ok')
    expect(classify('uiFps', 50, 60)).toBe('ok')
    expect(classify('jsFps', 49, 60)).toBe('warn')
    expect(classify('jsFps', 20, 60)).toBe('critical')
  })

  it('os limites de FPS seguem a taxa da tela', () => {
    expect(classify('uiFps', 60, 120)).toBe('warn')
    expect(classify('uiFps', 55, 120)).toBe('critical')
    expect(classify('uiFps', 110, 120)).toBe('ok')
  })

  it('CPU alta é ruim; memória não tem limite', () => {
    expect(classify('cpu', 60, 60)).toBe('ok')
    expect(classify('cpu', 61, 60)).toBe('warn')
    expect(classify('cpu', 150, 60)).toBe('critical')
    expect(classify('memory', 4e9, 60)).toBeNull()
  })
})

describe('escala', () => {
  it('usa a taxa da tela; sem ela, 60, 90 ou 120 pelo máximo visto', () => {
    expect(fpsCeiling(120, 30)).toBe(120)
    expect(fpsCeiling(null, 61)).toBe(60)
    expect(fpsCeiling(undefined, 88)).toBe(90)
    expect(fpsCeiling(null, 118)).toBe(120)
    expect(fpsCeiling(null, 0)).toBe(60)
  })

  it('CPU vai a 100, ou além quando passa de um núcleo', () => {
    expect(scaleFor('cpu', [5, 40], 60)).toEqual({ min: 0, max: 100 })
    expect(scaleFor('cpu', [180], 60)).toEqual({ min: 0, max: 200 })
    expect(scaleFor('uiFps', [10], 90)).toEqual({ min: 0, max: 90 })
  })

  it('memória acompanha a faixa observada, com uma faixa mínima', () => {
    const mb = 1024 * 1024
    const flat = scaleFor('memory', [200 * mb, 201 * mb], 60)
    expect(flat.min).toBeLessThan(200 * mb)
    expect(flat.max).toBeGreaterThan(201 * mb)
    expect(flat.max - flat.min).toBeGreaterThanOrEqual(32 * mb)
    const wide = scaleFor('memory', [100 * mb, 500 * mb], 60)
    expect(wide.min).toBeLessThanOrEqual(100 * mb)
    expect(wide.max).toBeGreaterThanOrEqual(500 * mb)
    expect(scaleFor('memory', [mb], 60).min).toBe(0)
  })
})

describe('gráfico', () => {
  it('liga amostras seguidas', () => {
    const g = sparkGeometry([sample(0), sample(5000, { uiFps: 30 }), sample(10_000, { uiFps: 0 })], 'uiFps', box())
    expect(g.path).toBe('M0 0 L50 5 L100 10')
    expect(g.dots).toEqual([])
    expect(g.last).toEqual({ x: 100, y: 10 })
  })

  it('uma lacuna quebra a linha em vez de cair a zero', () => {
    const g = sparkGeometry(
      [sample(0), sample(1000), sample(6000, { gap: true }), sample(7000)],
      'uiFps', box(),
    )
    expect(g.path).toBe('M0 0 L10 0 M60 0 L70 0')
  })

  it('amostra isolada vira ponto; amostra sem o valor também quebra a linha', () => {
    const g = sparkGeometry(
      [sample(1000), sample(2000, { uiFps: null }), sample(3000), sample(4000, { gap: true })],
      'uiFps', box(),
    )
    expect(g.path).toBe('')
    expect(g.dots).toEqual([{ x: 10, y: 0 }, { x: 30, y: 0 }, { x: 40, y: 0 }])
  })

  it('uma única amostra é um ponto e o valor atual', () => {
    const g = sparkGeometry([sample(5000)], 'cpu', box({ scale: { min: 0, max: 100 } }))
    expect(g.dots).toEqual([{ x: 50, y: 9 }])
    expect(g.last).toEqual({ x: 50, y: 9 })
  })

  it('fica dentro da janela e da escala', () => {
    const g = sparkGeometry([sample(-500), sample(2000, { uiFps: 75 }), sample(3000, { uiFps: -1 })], 'uiFps', box())
    expect(g.path).toBe('M20 0 L30 10')
  })
})

describe('resumo e formato', () => {
  it('mínimo, média e máximo', () => {
    expect(stats([])).toBeNull()
    expect(stats([30, 60, 60])).toEqual({ min: 30, avg: 50, max: 60 })
  })

  it('formata cada métrica', () => {
    expect(formatValue('memory', 187654144)).toBe('179 MB')
    expect(formatValue('memory', 3 * 1024 ** 3)).toBe('3.00 GB')
    expect(formatValue('cpu', 4.25)).toBe('4.3%')
    expect(formatValue('jsFps', 0.4)).toBe('0.4')
    expect(formatValue('uiFps', 59.6)).toBe('60')
  })
})

describe('sinal', () => {
  it('distingue ao vivo, aguardando, sem métricas, sem sinal e desconectado', () => {
    expect(signalOf(sample(9000), true, 0, 10_000)).toEqual({ kind: 'live' })
    expect(signalOf(undefined, true, 8000, 10_000)).toEqual({ kind: 'waiting' })
    expect(signalOf(undefined, true, 0, 10_000)).toEqual({ kind: 'none' })
    expect(signalOf(sample(5000), true, 0, 10_000)).toEqual({ kind: 'stale', since: 5000 })
    // Depois de um reload, o histórico antigo não conta como sinal.
    expect(signalOf(sample(1000), true, 9000, 10_000)).toEqual({ kind: 'waiting' })
    expect(signalOf(sample(9000), false, null, 10_000)).toEqual({ kind: 'disconnected' })
  })
})

describe('lotes', () => {
  it('acrescenta por dispositivo, limpa antes de acrescentar e respeita o limite', () => {
    let series = applyPerformanceBatch({}, { cleared: [], appended: [{ deviceId: 'a', samples: [sample(1)] }] }, false)
    series = applyPerformanceBatch(series, {
      cleared: ['a'],
      appended: [{ deviceId: 'a', samples: [sample(2)] }, { deviceId: 'b', samples: [sample(3)] }],
    }, false)
    expect(series.a!.map((s) => s.at)).toEqual([2])
    expect(series.b!.map((s) => s.at)).toEqual([3])

    const many = Array.from({ length: CAPACITY + 5 }, (_, i) => sample(i))
    series = applyPerformanceBatch(series, { cleared: [], appended: [{ deviceId: 'b', samples: many }] }, false)
    expect(series.b).toHaveLength(CAPACITY)
    expect(series.b!.at(-1)!.at).toBe(CAPACITY + 4)

    expect(applyPerformanceBatch(series, { cleared: [], appended: [] }, true)).toEqual({})
  })
})
