import { afterEach, describe, expect, it, vi } from 'vitest'
import { createClient, metroPattern, type Environment } from '../src/client'
import { LOG_REASONS } from '../src/logs/pump'
import { FakeLogs, FakeSocket, fakeXhrClass, logcatLine } from './fakes'

function setup(extra: Partial<Environment> = {}) {
  const Xhr = fakeXhrClass()
  const sockets: { url: string; socket: FakeSocket }[] = []
  const environment: Environment = {
    dev: true,
    device: { name: 'Pixel', platform: 'android', osVersion: '35' },
    scriptURL: 'http://10.0.0.5:8081/index.bundle?platform=android',
    XMLHttpRequest: Xhr,
    createSocket: (url) => {
      const socket = new FakeSocket()
      sockets.push({ url, socket })
      return socket
    },
    warn: vi.fn(),
    ...extra,
  }
  const client = createClient(() => environment)
  cleanup = client.disconnect
  return { client, Xhr, sockets }
}
let cleanup = () => {}
afterEach(() => cleanup())

const request = (Xhr: ReturnType<typeof fakeXhrClass>, url: string) => {
  const xhr = new Xhr()
  xhr.open('GET', url)
  xhr.send()
  return xhr
}

describe('cliente', () => {
  it('fora de desenvolvimento não instrumenta nem conecta', () => {
    const { client, Xhr, sockets } = setup({ dev: false })
    const send = Xhr.prototype.send
    client.connect({ appName: 'Loja' })
    expect(Xhr.prototype.send).toBe(send)
    expect(sockets).toEqual([])
  })

  it('captura desde o connect, antes de o socket abrir', () => {
    const { client, Xhr, sockets } = setup()
    client.connect({ appName: 'Loja' })
    request(Xhr, 'https://api.test/cedo')
    request(Xhr, 'http://10.0.0.5:8081/symbolicate')
    const { socket, url } = sockets[0]!
    socket.open()
    expect(url).toBe('ws://localhost:8552')
    expect(socket.sent.map((m) => m.type)).toEqual(['hello', 'network.request'])
    const [hello, event] = socket.sent
    expect(hello).toMatchObject({ protocol: 1, sdk: { name: 'react-native' }, app: { name: 'Loja' }, device: { name: 'Pixel' } })
    expect(event.id).toBe(`${hello.device.id}-1`)
  })

  it('conectar de novo substitui a conexão anterior sem duplicar', () => {
    const { client, Xhr, sockets } = setup()
    client.connect({ appName: 'Loja' })
    client.connect({ appName: 'Loja', host: '192.168.0.2', port: 9000 })
    request(Xhr, 'https://api.test/x')
    sockets.forEach(({ socket }) => socket.open())
    expect(sockets[0]!.socket.closed).toBe(true)
    expect(sockets[1]!.url).toBe('ws://192.168.0.2:9000')
    expect(sockets[1]!.socket.sent.filter((m) => m.type === 'network.request')).toHaveLength(1)
  })

  it('uma falha do ambiente não chega ao app', () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {})
    const client = createClient(() => {
      throw new Error('sem ambiente')
    })
    expect(() => client.connect({ appName: 'x' })).not.toThrow()
    expect(warn).toHaveBeenCalled()
    warn.mockRestore()
  })

  it('ignora só os endereços do Metro', () => {
    const pattern = metroPattern('http://10.0.0.5:8081/index.bundle')
    expect(pattern.test('http://10.0.0.5:8081/symbolicate')).toBe(true)
    expect(pattern.test('http://10.0.0.5:8081/status?x=1')).toBe(true)
    expect(pattern.test('http://10.0.0.5:8081/statuses')).toBe(false)
    expect(pattern.test('https://api.test/status')).toBe(false)
    expect(metroPattern(undefined).test('http://localhost:8081/symbolicate')).toBe(true)
    expect(metroPattern('file:///android_asset/index.android.bundle').test('https://api.test/logs')).toBe(false)
  })
})

describe('métricas', () => {
  function withPerformance(extra: Partial<Environment> = {}) {
    let appListener: ((state: string) => void) | null = null
    const removed = vi.fn()
    const frames = { requested: 0, cancelled: 0 }
    const native = { start: vi.fn(), stop: vi.fn(), read: vi.fn(async () => ({ frames: 0, uptime: 0, cpuTime: 0 })) }
    const appState = {
      currentState: 'active' as string | null,
      addEventListener: (_: 'change', listener: (state: string) => void) => {
        appListener = listener
        return { remove: removed }
      },
    }
    const ctx = setup({
      performance: {
        native,
        requestAnimationFrame: () => ++frames.requested,
        cancelAnimationFrame: () => frames.cancelled++,
        monotonic: () => Date.now(),
        appState,
      },
      ...extra,
    })
    return { ...ctx, native, appState, removed, setAppState: (state: string) => appListener?.(state) }
  }

  const samples = (socket: FakeSocket) => socket.sent.filter((m) => m.type === 'performance.sample')

  it('coleta só com a conexão aberta e nunca põe amostras na fila', async () => {
    vi.useFakeTimers()
    const { client, sockets, native } = withPerformance()
    client.connect({ appName: 'Loja' })
    await vi.advanceTimersByTimeAsync(3000)
    expect(native.start).not.toHaveBeenCalled()

    const { socket } = sockets[0]!
    socket.open()
    expect(native.start).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(2000)
    expect(samples(socket)).toHaveLength(2)
    expect(socket.sent[0].type).toBe('hello')

    socket.drop()
    expect(native.stop).toHaveBeenCalledTimes(1)
    // Desconectado por 3 s: nada coletado, nada na fila.
    await vi.advanceTimersByTimeAsync(3000)
    const { socket: next } = sockets[1]!
    next.open()
    expect(samples(next)).toEqual([])
    vi.useRealTimers()
  })

  it('para em segundo plano e volta em primeiro plano', async () => {
    vi.useFakeTimers()
    const { client, sockets, native, setAppState } = withPerformance()
    client.connect({ appName: 'Loja' })
    const { socket } = sockets[0]!
    socket.open()
    setAppState('background')
    expect(native.stop).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(3000)
    expect(samples(socket)).toEqual([])
    setAppState('active')
    expect(native.start).toHaveBeenCalledTimes(2)
    await vi.advanceTimersByTimeAsync(1000)
    expect(samples(socket)).toHaveLength(1)
    vi.useRealTimers()
  })

  it('não começa se o app conecta em segundo plano', () => {
    const { client, sockets, native, appState } = withPerformance()
    appState.currentState = 'background'
    client.connect({ appName: 'Loja' })
    sockets[0]!.socket.open()
    expect(native.start).not.toHaveBeenCalled()
  })

  it('performance: false desliga a coleta', () => {
    const { client, sockets, native, removed } = withPerformance()
    client.connect({ appName: 'Loja', performance: false })
    sockets[0]!.socket.open()
    expect(native.start).not.toHaveBeenCalled()
    client.disconnect()
    expect(removed).not.toHaveBeenCalled()
  })

  it('desconectar para a coleta e solta o AppState', () => {
    const { client, sockets, native, removed } = withPerformance()
    client.connect({ appName: 'Loja' })
    sockets[0]!.socket.open()
    client.disconnect()
    expect(native.stop).toHaveBeenCalled()
    expect(removed).toHaveBeenCalled()
  })

  it('fora de desenvolvimento não coleta', () => {
    const { client, sockets, native } = withPerformance({ dev: false })
    client.connect({ appName: 'Loja' })
    expect(sockets).toEqual([])
    expect(native.start).not.toHaveBeenCalled()
  })
})

describe('logs nativos no cliente', () => {
  afterEach(() => vi.useRealTimers())

  it('informa o status ao abrir e envia os logs sem passar pela fila', async () => {
    vi.useFakeTimers()
    const native = new FakeLogs()
    const { client, sockets } = setup({ nativeLogs: { native } })
    client.connect({ appName: 'Loja' })
    const { socket } = sockets[0]!
    native.lines = [logcatLine('1764300000.000001', 1, 'W', 'OkHttp', 'lento'), logcatLine('1764300000.5', 1, 'I', 'A', 'b')]
    socket.open()
    await vi.advanceTimersByTimeAsync(1000)
    expect(socket.sent.map((m) => m.type)).toEqual(['hello', 'native.logs.status', 'native.logs', 'native.logs'])
    expect(socket.sent[2].entries[0]).toMatchObject({ level: 'warn', tag: 'OkHttp', message: 'lento' })

    socket.drop()
    expect(native.stopped).toBe(1)
    await vi.advanceTimersByTimeAsync(600)
    const next = sockets[1]!.socket
    next.open()
    await vi.advanceTimersByTimeAsync(0)
    // Nada ficou na fila durante a queda; o status é informado de novo.
    expect(next.sent.map((m) => m.type)).toEqual(['hello', 'native.logs.status'])
  })

  it('explica por que não captura', async () => {
    vi.useFakeTimers()
    const native = new FakeLogs()
    const off = setup({ nativeLogs: { native } })
    off.client.connect({ appName: 'Loja', nativeLogs: false })
    off.sockets[0]!.socket.open()
    await vi.advanceTimersByTimeAsync(0)
    expect(off.sockets[0]!.socket.sent[1]).toEqual({ type: 'native.logs.status', capturing: false, reason: LOG_REASONS.disabled })
    expect(native.started).toBe(0)
    off.client.disconnect()

    const ios = setup({ nativeLogs: { native: null }, device: { name: 'iPhone', platform: 'ios', osVersion: '18' } })
    ios.client.connect({ appName: 'Loja' })
    ios.sockets[0]!.socket.open()
    await vi.advanceTimersByTimeAsync(0)
    expect(ios.sockets[0]!.socket.sent[1]).toMatchObject({ capturing: false, reason: LOG_REASONS.ios })
  })

  it('disconnect para a captura', async () => {
    vi.useFakeTimers()
    const native = new FakeLogs()
    const { client, sockets } = setup({ nativeLogs: { native } })
    client.connect({ appName: 'Loja' })
    sockets[0]!.socket.open()
    await vi.advanceTimersByTimeAsync(0)
    client.disconnect()
    expect(native.stopped).toBe(1)
  })
})
