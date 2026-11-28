import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { Connection, type ConnectionOptions } from '../src/connection'
import type { Message } from '../src/protocol'
import { FakeSocket } from './fakes'

const hello: Message = {
  type: 'hello', protocol: 1, sdk: { name: 'react-native', version: '0' },
  device: { id: 's', name: 'n', platform: 'android', osVersion: '1' }, app: { name: 'a' },
}
const event = (id: string): Message => ({
  type: 'network.request', id, time: 0, method: 'GET', url: 'u', headers: [],
})

function setup(extra: Partial<ConnectionOptions> = {}) {
  const sockets: FakeSocket[] = []
  const connection = new Connection({
    url: 'ws://x', hello,
    createSocket: () => {
      const socket = new FakeSocket()
      sockets.push(socket)
      return socket
    },
    ...extra,
  })
  const last = () => sockets[sockets.length - 1]!
  return { connection, sockets, last }
}
const ids = (socket: FakeSocket) => socket.sent.map((m) => m.id ?? m.type)

beforeEach(() => vi.useFakeTimers())
afterEach(() => vi.useRealTimers())

describe('conexão', () => {
  it('envia o hello antes da fila e depois direto', () => {
    const { connection, last } = setup()
    connection.send(event('1'))
    connection.send(event('2'))
    expect(last().sent).toEqual([])
    last().open()
    connection.send(event('3'))
    expect(ids(last())).toEqual(['hello', '1', '2', '3'])
  })

  it('reconecta indefinidamente com intervalo crescente até 5 s', () => {
    const { sockets, last } = setup()
    for (const delay of [500, 1000, 2000, 4000, 5000, 5000, 5000]) {
      const count = sockets.length
      last().drop()
      vi.advanceTimersByTime(delay - 1)
      expect(sockets.length).toBe(count)
      vi.advanceTimersByTime(1)
      expect(sockets.length).toBe(count + 1)
    }
    last().open()
    const count = sockets.length
    last().drop()
    vi.advanceTimersByTime(500)
    expect(sockets.length).toBe(count + 1)
  })

  it('repete o hello a cada conexão', () => {
    const { connection, last } = setup()
    last().open()
    last().drop()
    connection.send(event('1'))
    vi.advanceTimersByTime(500)
    last().open()
    expect(ids(last())).toEqual(['hello', '1'])
  })

  it('descarta os mais antigos e informa quantos', () => {
    const { connection, last } = setup({ maxQueued: 2 })
    for (const id of ['1', '2', '3', '4']) connection.send(event(id))
    last().open()
    expect(last().sent.slice(1)).toEqual([{ type: 'dropped', count: 2 }, event('3'), event('4')])
  })

  it('respeita o limite em bytes', () => {
    const size = JSON.stringify(event('1')).length
    const { connection, last } = setup({ maxQueuedBytes: size * 2 })
    for (const id of ['1', '2', '3']) connection.send(event(id))
    last().open()
    expect(ids(last())).toEqual(['hello', 'dropped', '2', '3'])
  })

  it('para ao ter a versão recusada', () => {
    const warn = vi.fn()
    const { connection, sockets, last } = setup({ warn })
    last().open()
    last().drop(4001, 'Protocolo 1 não suportado')
    connection.send(event('1'))
    vi.advanceTimersByTime(60_000)
    expect(sockets.length).toBe(1)
    expect(warn).toHaveBeenCalledWith('obtter: Protocolo 1 não suportado')
  })

  it('close encerra o socket e cancela a reconexão', () => {
    const { connection, sockets, last } = setup()
    last().drop()
    connection.close()
    vi.advanceTimersByTime(60_000)
    expect(sockets.length).toBe(1)

    const other = setup()
    other.last().open()
    other.connection.close()
    expect(other.last().closed).toBe(true)
  })

  it('tenta de novo se criar o socket falhar', () => {
    let calls = 0
    new Connection({
      url: 'ws://x', hello,
      createSocket: () => {
        calls++
        throw new Error('url')
      },
    })
    vi.advanceTimersByTime(500)
    expect(calls).toBe(2)
  })
})
