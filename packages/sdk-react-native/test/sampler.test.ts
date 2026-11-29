import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { Sampler, type NativePerformance, type NativeReading } from '../src/performance/sampler'
import type { PerformanceSample } from '../src/protocol'

/** Relógio, quadros e módulo nativo controlados pelo teste. */
function setup(native: NativePerformance | null = fakeNative()) {
  let clock = 0
  let nextFrame: (() => void) | null = null
  const emitted: PerformanceSample[] = []
  const sampler = new Sampler({
    native,
    emit: (sample) => emitted.push(sample),
    requestAnimationFrame: (callback) => {
      nextFrame = callback
      return 1
    },
    cancelAnimationFrame: () => (nextFrame = null),
    monotonic: () => clock,
    now: () => 1_000_000 + clock,
  })
  const frames = (count: number) => {
    for (let i = 0; i < count; i++) nextFrame?.()
  }
  /** Avança o relógio sem disparar o timer, como numa thread travada. */
  const advance = (ms: number) => (clock += ms)
  const tick = async (ms: number, jsFrames: number) => {
    frames(jsFrames)
    advance(ms)
    await sampler.tick()
  }
  return { sampler, emitted, frames, advance, tick, hasFrameRequest: () => nextFrame !== null }
}

function fakeNative() {
  const state: NativeReading = { frames: 0, uptime: 0, cpuTime: 0, memory: 150_000_000, refreshRate: 60 }
  return {
    state,
    start: vi.fn<() => void>(),
    stop: vi.fn<() => void>(),
    read: vi.fn(async (): Promise<NativeReading> => ({ ...state })),
  }
}

beforeEach(() => vi.useFakeTimers())
afterEach(() => vi.useRealTimers())

const flush = () => vi.advanceTimersByTimeAsync(0)

describe('amostrador', () => {
  it('calcula as taxas sobre o tempo decorrido', async () => {
    const native = fakeNative()
    const { sampler, emitted, tick } = setup(native)
    sampler.start()
    await flush()
    expect(native.start).toHaveBeenCalled()

    Object.assign(native.state, { frames: 58, uptime: 1000, cpuTime: 250, memory: 160_000_000 })
    await tick(1000, 59)
    expect(emitted).toEqual([{
      type: 'performance.sample', time: 1_001_000, interval: 1000,
      jsFps: 59, uiFps: 58, cpu: 25, refreshRate: 60, memory: 160_000_000,
    }])
  })

  it('uma thread JS travada gera uma amostra longa com JS FPS baixo, sem repetir o anterior', async () => {
    const native = fakeNative()
    const { sampler, emitted, tick, advance, frames } = setup(native)
    sampler.start()
    await flush()
    native.state.uptime = 1000
    await tick(1000, 60)

    // Travada por 5 s: dois quadros, nenhum tick. A UI continuou a 60 fps.
    frames(2)
    advance(5000)
    Object.assign(native.state, { frames: native.state.frames + 300, uptime: 6000 })
    await tick(0, 0)
    // Timers atrasados disparam em sequência; a janela curta é ignorada.
    advance(3)
    await sampler.tick()

    expect(emitted).toHaveLength(2)
    expect(emitted[1]).toMatchObject({ interval: 5000, jsFps: 0.4, uiFps: 60 })
  })

  it('sem módulo nativo envia só o JS FPS', async () => {
    const { sampler, emitted, tick } = setup(null)
    sampler.start()
    await tick(1000, 30)
    expect(emitted).toEqual([{ type: 'performance.sample', time: 1_001_000, interval: 1000, jsFps: 30 }])
  })

  it('uma leitura nativa que falha omite os campos dela e a seguinte cobre as duas janelas', async () => {
    const native = fakeNative()
    const { sampler, emitted, tick } = setup(native)
    sampler.start()
    await flush()
    native.read.mockRejectedValueOnce(new Error('falhou'))
    await tick(1000, 60)
    Object.assign(native.state, { frames: 120, uptime: 2000, cpuTime: 200 })
    await tick(1000, 60)
    expect(emitted[0]).toEqual({ type: 'performance.sample', time: 1_001_000, interval: 1000, jsFps: 60 })
    expect(emitted[1]).toMatchObject({ uiFps: 60, cpu: 10 })
  })

  it('um módulo com defeito ao iniciar não impede o JS FPS', async () => {
    const native = fakeNative()
    native.start.mockImplementation(() => {
      throw new Error('quebrado')
    })
    const { sampler, emitted, tick } = setup(native)
    sampler.start()
    await tick(1000, 60)
    expect(emitted[0]).toEqual({ type: 'performance.sample', time: 1_001_000, interval: 1000, jsFps: 60 })
    expect(native.read).not.toHaveBeenCalled()
  })

  it('parar cancela o quadro, o timer e o nativo; reiniciar começa uma janela nova', async () => {
    const native = fakeNative()
    const { sampler, emitted, tick, hasFrameRequest, advance } = setup(native)
    sampler.start()
    await flush()
    sampler.stop()
    expect(native.stop).toHaveBeenCalled()
    expect(hasFrameRequest()).toBe(false)
    await vi.advanceTimersByTimeAsync(5000)
    expect(emitted).toEqual([])

    // Em segundo plano por 60 s: a primeira amostra depois não cobre esse tempo.
    advance(60_000)
    sampler.start()
    await flush()
    native.state.uptime = 1000
    await tick(1000, 60)
    expect(emitted).toHaveLength(1)
    expect(emitted[0]!.interval).toBe(1000)
  })

  it('uma leitura que termina depois de parar é descartada', async () => {
    let resolve!: (reading: NativeReading) => void
    const native = fakeNative()
    const { sampler, emitted, advance } = setup(native)
    sampler.start()
    await flush()
    native.read.mockImplementationOnce(() => new Promise((r) => (resolve = r)))
    advance(1000)
    const pending = sampler.tick()
    sampler.stop()
    resolve({ frames: 60, uptime: 1000, cpuTime: 10 })
    await pending
    expect(emitted).toEqual([])
  })

  it('o timer dispara a cada segundo', async () => {
    const native = fakeNative()
    const { sampler, emitted, advance } = setup(native)
    sampler.start()
    advance(1000)
    await vi.advanceTimersByTimeAsync(1000)
    advance(1000)
    await vi.advanceTimersByTimeAsync(1000)
    expect(emitted).toHaveLength(2)
  })
})
