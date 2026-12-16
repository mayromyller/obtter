import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { LOG_REASONS, LogPump } from '../src/logs/pump'
import type { NativeLogs, NativeLogsStatus } from '../src/protocol'
import { FakeLogs, logcatLine as line } from './fakes'

type Sent = NativeLogs | NativeLogsStatus

function setup(native: FakeLogs | null = new FakeLogs()) {
  const sent: Sent[] = []
  let online = true
  const pump = new LogPump({
    native,
    reason: LOG_REASONS.missing,
    send: (message) => {
      if (!online) return false
      sent.push(structuredClone(message))
      return true
    },
    now: () => 5,
  })
  return { pump, sent, native: native!, setOnline: (value: boolean) => (online = value) }
}

const logs = (sent: Sent[]) => sent.filter((m): m is NativeLogs => m.type === 'native.logs')
const messages = (sent: Sent[]) => logs(sent).flatMap((m) => m.entries.map((e) => e.message))
const T = '1764300000.123456'

beforeEach(() => vi.useFakeTimers())
afterEach(() => vi.useRealTimers())

describe('envio dos logs nativos', () => {
  it('sem o módulo, só informa o motivo', async () => {
    const { pump, sent } = setup(null)
    pump.open()
    await vi.advanceTimersByTimeAsync(2000)
    expect(sent).toEqual([{ type: 'native.logs.status', capturing: false, reason: LOG_REASONS.missing }])
  })

  it('informa a captura, envia o crash anterior e depois as linhas a cada leitura', async () => {
    const { pump, sent, native } = setup()
    native.crashes = [line(T, 4100, 'E', 'AndroidRuntime', 'FATAL EXCEPTION: main', 4100), line(T, 4100, 'E', 'AndroidRuntime', 'boom', 4100)]
    native.lines = [line(T, 1, 'I', 'A', 'um'), line(T, 1, 'I', 'B', 'dois')]
    pump.open()
    await vi.advanceTimersByTimeAsync(0)
    expect(native.started).toBe(1)
    expect(sent[0]).toEqual({ type: 'native.logs.status', capturing: true })
    expect(logs(sent)[0]!.entries).toEqual([expect.objectContaining({ message: 'FATAL EXCEPTION: main\nboom', previousRun: true, pid: 4100 })])

    await vi.advanceTimersByTimeAsync(500)
    // A última espera a leitura seguinte.
    expect(messages(sent)).toEqual(['FATAL EXCEPTION: main\nboom', 'um'])
    await vi.advanceTimersByTimeAsync(500)
    expect(messages(sent)).toEqual(['FATAL EXCEPTION: main\nboom', 'um', 'dois'])
    const last = logs(sent)
    expect(last[last.length - 1]!.entries[0]!.previousRun).toBeUndefined()
  })

  it('para ao fechar e informa de novo ao reabrir', async () => {
    const { pump, sent, native } = setup()
    pump.open()
    await vi.advanceTimersByTimeAsync(0)
    pump.close()
    expect(native.stopped).toBe(1)
    native.lines = [line(T, 1, 'I', 'A', 'fechado')]
    await vi.advanceTimersByTimeAsync(2000)
    expect(messages(sent)).toEqual([])
    pump.open()
    await vi.advanceTimersByTimeAsync(1000)
    expect(native.started).toBe(2)
    expect(sent.filter((m) => m.type === 'native.logs.status')).toHaveLength(2)
    expect(messages(sent)).toEqual(['fechado'])
  })

  it('uma falha ao iniciar vira o motivo', async () => {
    const { pump, sent, native } = setup()
    native.failStart = new Error('Precisa do Android 7.0 ou mais novo.')
    pump.open()
    await vi.advanceTimersByTimeAsync(1000)
    expect(sent).toEqual([{ type: 'native.logs.status', capturing: false, reason: 'Precisa do Android 7.0 ou mais novo.' }])
    native.failStart = Object.assign(new Error(''), { message: '' })
    pump.close()
    pump.open()
    await vi.advanceTimersByTimeAsync(0)
    expect(sent[sent.length - 1]).toMatchObject({ capturing: false, reason: LOG_REASONS.failed })
  })

  it('guarda o que não saiu e envia junto com os descartes', async () => {
    const { pump, sent, native, setOnline } = setup()
    pump.open()
    await vi.advanceTimersByTimeAsync(0)
    setOnline(false)
    native.lines = [line(T, 1, 'I', 'A', 'guardada')]
    native.dropped = 4
    await vi.advanceTimersByTimeAsync(1000)
    expect(messages(sent)).toEqual([])
    setOnline(true)
    await vi.advanceTimersByTimeAsync(500)
    expect(logs(sent)).toEqual([{ type: 'native.logs', dropped: 4, entries: [expect.objectContaining({ message: 'guardada' })] }])
  })

  it('divide lotes grandes em mensagens menores', async () => {
    const { pump, sent, native } = setup()
    pump.open()
    await vi.advanceTimersByTimeAsync(0)
    native.lines = Array.from({ length: 40 }, (_, i) => line(T, i, 'D', 'Grande', 'x'.repeat(30_000)))
    await vi.advanceTimersByTimeAsync(1000)
    const batches = logs(sent)
    expect(batches.length).toBeGreaterThan(1)
    expect(batches.flatMap((b) => b.entries)).toHaveLength(40)
    for (const batch of batches) expect(JSON.stringify(batch).length).toBeLessThan(600 * 1024)
  })

  it('um módulo com defeito não chega ao app', async () => {
    const native = new FakeLogs()
    native.drain = () => Promise.reject(new Error('quebrou'))
    native.readCrashes = () => {
      throw new Error('quebrou')
    }
    native.stop = () => {
      throw new Error('quebrou')
    }
    const { pump, sent } = setup(native)
    pump.open()
    await vi.advanceTimersByTimeAsync(2000)
    expect(() => pump.close()).not.toThrow()
    expect(sent).toEqual([{ type: 'native.logs.status', capturing: true }])
  })
})
