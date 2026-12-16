// Leva os logs nativos do módulo Kotlin ao desktop. Roda só com a conexão aberta. O nativo retoma
// do último horário entregue, então nada se repete depois de um reload ou de uma queda.
// Nunca chama `warn`: o aviso iria para o logcat e voltaria como log.
import type { LogEntry, NativeLogs, NativeLogsStatus } from '../protocol'
import { LogGrouper } from './logcat'

export interface NativeLogsModule {
  /** Inicia o logcat do próprio processo. Rejeita com o motivo quando não dá. */
  start(): Promise<void>
  stop(): void
  /** Linhas cruas desde a última chamada e quantas o buffer nativo descartou. */
  drain(): Promise<{ lines: string[]; dropped: number }>
  /** Linhas do buffer de crash escritas por execuções anteriores e ainda não lidas. */
  readCrashes(): Promise<{ lines: string[] }>
}

/** Motivos mostrados no desktop quando não há captura. */
export const LOG_REASONS = {
  disabled: 'Desligado em connect({ nativeLogs: false }).',
  ios: 'Logs nativos ainda não são capturados no iOS.',
  platform: 'Logs nativos só são capturados no Android.',
  missing: 'Módulo nativo ausente: recompile o app depois de instalar o SDK.',
  failed: 'Falha ao iniciar a captura de logs nativos.',
} as const

export interface LogPumpOptions {
  /** `null`: não há captura, e `reason` diz por quê. */
  native: NativeLogsModule | null
  reason: string
  /** Devolve `false` quando a mensagem não saiu. */
  send: (message: NativeLogs | NativeLogsStatus) => boolean
  /** Relógio de parede, em ms. */
  now: () => number
  intervalMs?: number
}

/** Entradas guardadas enquanto não dá para enviar. */
const MAX_OUTBOX = 5000
/** Tamanho aproximado de uma mensagem, bem abaixo do limite do desktop. */
const MAX_BATCH_CHARS = 512 * 1024

export class LogPump {
  private opened = false
  /** Muda a cada `open`/`close`, para descartar respostas de uma abertura anterior. */
  private generation = 0
  private timer: ReturnType<typeof setInterval> | undefined
  private draining = false
  private outbox: LogEntry[] = []
  private dropped = 0
  private readonly live: LogGrouper
  private readonly intervalMs: number

  constructor(private readonly options: LogPumpOptions) {
    this.live = new LogGrouper(options.now)
    this.intervalMs = options.intervalMs ?? 500
  }

  open(): void {
    if (this.opened) return
    this.opened = true
    const generation = ++this.generation
    const native = this.options.native
    if (!native) {
      this.options.send({ type: 'native.logs.status', capturing: false, reason: this.options.reason })
      return
    }
    Promise.resolve()
      .then(() => native.start())
      .then(
        () => {
          if (generation !== this.generation) return
          this.options.send({ type: 'native.logs.status', capturing: true })
          this.flush()
          this.timer = setInterval(() => void this.tick(generation), this.intervalMs)
          void this.readCrashes(native, generation)
        },
        (error) => {
          if (generation !== this.generation) return
          this.options.send({ type: 'native.logs.status', capturing: false, reason: reasonOf(error) })
        },
      )
  }

  close(): void {
    if (!this.opened) return
    this.opened = false
    this.generation++
    clearInterval(this.timer)
    this.draining = false
    try {
      this.options.native?.stop()
    } catch {
      // O processo do logcat morre com o app de qualquer jeito.
    }
  }

  dispose(): void {
    this.close()
    this.outbox = []
    this.dropped = 0
  }

  /** Público para os testes. */
  async tick(generation = this.generation): Promise<void> {
    const native = this.options.native
    if (!native || this.draining) return
    this.draining = true
    let result: { lines: string[]; dropped: number } | null
    try {
      result = await native.drain()
    } catch {
      result = null
    }
    if (generation === this.generation) this.draining = false
    // Mesmo depois de fechar, as linhas lidas valem: o nativo já as considera entregues.
    if (result) {
      this.dropped += result.dropped
      // Uma leitura vazia fecha a entrada que esperava continuação.
      this.keep(result.lines.length ? this.live.push(result.lines) : this.live.flush())
    }
    if (generation === this.generation) this.flush()
  }

  private async readCrashes(native: NativeLogsModule, generation: number): Promise<void> {
    let lines: string[]
    try {
      ;({ lines } = await native.readCrashes())
    } catch {
      return
    }
    const grouper = new LogGrouper(this.options.now)
    const entries = [...grouper.push(lines), ...grouper.flush()].map((entry) => ({ ...entry, previousRun: true }))
    // São de antes de tudo o que está na fila.
    this.outbox.unshift(...entries)
    this.keep([])
    if (generation === this.generation) this.flush()
  }

  private keep(entries: LogEntry[]): void {
    for (const entry of entries) this.outbox.push(entry)
    const extra = this.outbox.length - MAX_OUTBOX
    if (extra > 0) {
      this.outbox.splice(0, extra)
      this.dropped += extra
    }
  }

  private flush(): void {
    if (!this.opened) return
    while (this.outbox.length || this.dropped) {
      const count = batchSize(this.outbox)
      const message: NativeLogs = { type: 'native.logs', entries: this.outbox.slice(0, count), dropped: this.dropped }
      if (!this.options.send(message)) return
      this.outbox.splice(0, count)
      this.dropped = 0
    }
  }
}

/** Quantas entradas cabem numa mensagem; pelo menos uma. */
function batchSize(entries: LogEntry[]): number {
  let chars = 0
  for (let i = 0; i < entries.length; i++) {
    chars += entries[i]!.message.length + entries[i]!.tag.length + 120
    if (chars > MAX_BATCH_CHARS) return Math.max(1, i)
  }
  return entries.length
}

function reasonOf(error: unknown): string {
  const message = (error as { message?: unknown } | null)?.message
  return typeof message === 'string' && message ? message : LOG_REASONS.failed
}
