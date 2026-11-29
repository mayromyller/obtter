// Mede JS FPS com `requestAnimationFrame` e lê os contadores do módulo nativo a cada segundo.
// As taxas são calculadas sobre o tempo realmente decorrido: depois de um travamento da
// thread JS, a amostra cobre a janela inteira em vez de repetir o último valor.
import type { PerformanceSample } from '../protocol'

/** Totais acumulados desde `start()`, lidos do módulo nativo. */
export interface NativeReading {
  /** Quadros vistos na thread principal. */
  frames: number
  /** Relógio monotônico do aparelho, em ms. */
  uptime: number
  /** Tempo de CPU do processo, em ms. */
  cpuTime: number
  /** Memória residente (RSS), em bytes. */
  memory?: number
  /** Hz. */
  refreshRate?: number
}

export interface NativePerformance {
  start(): void
  stop(): void
  read(): Promise<NativeReading>
}

export interface SamplerOptions {
  /** `null`: plataforma sem o módulo; só JS FPS. */
  native: NativePerformance | null
  emit: (sample: PerformanceSample) => void
  requestAnimationFrame: (callback: () => void) => number
  cancelAnimationFrame: (id: number) => void
  /** Relógio monotônico, em ms. */
  monotonic: () => number
  /** Relógio de parede, em ms. */
  now: () => number
  intervalMs?: number
}

interface Previous {
  at: number
  jsFrames: number
  native?: NativeReading
}

const round = (value: number, digits: number) => {
  const factor = 10 ** digits
  return Math.round(value * factor) / factor
}

export class Sampler {
  private running = false
  /** Muda a cada `start`/`stop`, para descartar leituras de uma sessão anterior. */
  private generation = 0
  private frameId: number | undefined
  private timer: ReturnType<typeof setInterval> | undefined
  private jsFrames = 0
  private previous: Previous | null = null
  private reading = false
  private native: NativePerformance | null
  private readonly intervalMs: number

  constructor(private readonly options: SamplerOptions) {
    this.native = options.native
    this.intervalMs = options.intervalMs ?? 1000
  }

  get isRunning(): boolean {
    return this.running
  }

  start(): void {
    if (this.running) return
    this.running = true
    const generation = ++this.generation
    this.jsFrames = 0
    const frame = () => {
      if (generation !== this.generation) return
      this.jsFrames++
      this.frameId = this.options.requestAnimationFrame(frame)
    }
    this.frameId = this.options.requestAnimationFrame(frame)

    try {
      this.native?.start()
    } catch {
      // Um módulo com defeito não impede o JS FPS.
      this.native = null
    }
    this.previous = { at: this.options.monotonic(), jsFrames: 0 }
    this.readNative().then((reading) => {
      if (generation === this.generation && this.previous && !this.previous.native) {
        this.previous.native = reading
      }
    })
    this.timer = setInterval(() => void this.tick(), this.intervalMs)
  }

  stop(): void {
    if (!this.running) return
    this.running = false
    this.generation++
    clearInterval(this.timer)
    if (this.frameId !== undefined) this.options.cancelAnimationFrame(this.frameId)
    this.frameId = undefined
    this.previous = null
    this.reading = false
    try {
      this.native?.stop()
    } catch {
      this.native = null
    }
  }

  /** Público para os testes. */
  async tick(): Promise<void> {
    const previous = this.previous
    if (!previous || this.reading) return
    const generation = this.generation
    const at = this.options.monotonic()
    const elapsed = at - previous.at
    // Timers atrasados por um travamento podem disparar em sequência; uma janela curta
    // demais daria taxas sem sentido, então a anterior continua valendo.
    if (elapsed < this.intervalMs / 2) return
    const frames = this.jsFrames

    this.reading = true
    const reading = await this.readNative()
    // Parou ou reiniciou enquanto lia: `stop()` já zerou o estado.
    if (generation !== this.generation) return
    this.reading = false

    const sample: PerformanceSample = {
      type: 'performance.sample',
      time: this.options.now(),
      interval: Math.round(elapsed),
      jsFps: round(((frames - previous.jsFrames) * 1000) / elapsed, 1),
    }
    const before = previous.native
    if (reading && before) {
      const nativeElapsed = reading.uptime - before.uptime
      if (nativeElapsed > 0) {
        sample.uiFps = round(((reading.frames - before.frames) * 1000) / nativeElapsed, 1)
        sample.cpu = round(((reading.cpuTime - before.cpuTime) / nativeElapsed) * 100, 1)
      }
    }
    if (reading?.refreshRate) sample.refreshRate = round(reading.refreshRate, 1)
    if (reading?.memory !== undefined) sample.memory = reading.memory

    // Sem leitura nesta janela, a próxima diferença cobre as duas.
    this.previous = { at, jsFrames: frames, native: reading ?? before }
    this.options.emit(sample)
  }

  private async readNative(): Promise<NativeReading | undefined> {
    if (!this.native) return undefined
    try {
      const reading = await this.native.read()
      return reading && typeof reading.frames === 'number' ? reading : undefined
    } catch {
      return undefined
    }
  }
}
