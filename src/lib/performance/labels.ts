// Nomes e textos das métricas, usados na Performance e na Overview.
import { lastWith } from './metrics'
import type { MetricKey, Sample } from './types'

export interface MetricInfo {
  metric: MetricKey
  title: string
  unit: string
}

export const METRICS: MetricInfo[] = [
  { metric: 'uiFps', title: 'fps da UI', unit: 'fps' },
  { metric: 'jsFps', title: 'fps do JS', unit: 'fps' },
  { metric: 'memory', title: 'RAM', unit: '' },
  { metric: 'cpu', title: 'CPU', unit: '' },
]

/** O que o número mede. */
export function metricNote(metric: MetricKey, refreshRate: number | null): string {
  if (metric === 'uiFps') return `Thread principal${refreshRate ? ` · tela de ${Math.round(refreshRate)} Hz` : ''}`
  if (metric === 'jsFps') return 'requestAnimationFrame na thread JS'
  if (metric === 'memory') return 'Residente do processo (RSS)'
  return 'Do processo · 100% = um núcleo'
}

/** Só diz que falta quando nenhuma amostra trouxe o campo. */
export function unavailableReason(metric: MetricKey, samples: Sample[], platform: string | null): string | null {
  if (!samples.length || lastWith(samples, metric)) return null
  if (metric === 'jsFps') return 'O app não envia esta métrica.'
  if (platform === 'ios') return 'Ainda não medida no iOS: o SDK não tem o código nativo para iOS.'
  return 'O app não tem o módulo nativo do SDK. Recompile o app depois de instalar o SDK.'
}

export const LEVEL_TONE = { ok: 'var(--ok)', warn: 'var(--warn)', critical: 'var(--bad)' } as const
