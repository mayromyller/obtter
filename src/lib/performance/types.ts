export interface Sample {
  /** Chegada ao desktop, em ms desde a época. */
  at: number
  /** Relógio do aparelho. */
  time: number
  interval: number | null
  /** Faltaram amostras antes desta. */
  gap: boolean
  uiFps: number | null
  jsFps: number | null
  refreshRate: number | null
  /** Bytes. */
  memory: number | null
  /** % de um núcleo. */
  cpu: number | null
}

export interface PerformanceBatch {
  /** Aplicado antes de `appended`. */
  cleared: string[]
  appended: { deviceId: string; samples: Sample[] }[]
}

export type MetricKey = 'uiFps' | 'jsFps' | 'memory' | 'cpu'
