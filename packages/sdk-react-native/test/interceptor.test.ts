import { afterEach, describe, expect, it, vi } from 'vitest'
import { install, type InterceptorOptions } from '../src/network/interceptor'
import type { NetworkMessage } from '../src/protocol'
import { fakeXhrClass } from './fakes'

const cleanups: (() => void)[] = []
afterEach(() => {
  cleanups.splice(0).forEach((undo) => undo())
  vi.unstubAllGlobals()
})

function setup(extra: Partial<InterceptorOptions> = {}, Xhr = fakeXhrClass()) {
  const messages: any[] = []
  let clock = 1000
  const options: InterceptorOptions = {
    emit: (message: NetworkMessage) => messages.push(message),
    session: 's', maxBodyBytes: 100, ignoreUrls: [], redactHeaders: [],
    now: () => (clock += 10),
    ...extra,
  }
  const uninstall = install(Xhr, options)
  cleanups.push(uninstall)
  const send = (method = 'get', url = 'https://api.test/x', body?: unknown) => {
    const xhr = new Xhr()
    xhr.open(method, url)
    xhr.send(body)
    return xhr
  }
  return { Xhr, messages, send, uninstall, options }
}

describe('interceptor', () => {
  it('emite requisição e resposta sem alterar o que o app faz', () => {
    const { Xhr, messages } = setup()
    const xhr = new Xhr()
    xhr.open('post', 'https://api.test/x', true)
    xhr.setRequestHeader('X-B', '1')
    xhr.setRequestHeader('x-b', '2')
    xhr.send('oi')
    expect(xhr.opened).toEqual(['post', 'https://api.test/x', true])
    expect(xhr.requestHeaders).toEqual([['X-B', '1'], ['x-b', '2']])
    expect(xhr.sent).toEqual(['oi'])

    xhr.responseURL = 'https://api.test/destino'
    xhr.reply(201, '{"id":1}')
    expect(messages).toEqual([
      { type: 'network.request', id: 's-1', method: 'POST', time: 1010, url: 'https://api.test/x', headers: [['X-B', '1, 2']], body: { kind: 'text', text: 'oi', size: 2, truncated: false } },
      { type: 'network.response', id: 's-1', method: 'POST', time: 1020, duration: 10, url: 'https://api.test/destino', status: 201, headers: [['content-type', 'application/json'], ['x-a', '1:2']], body: { kind: 'text', text: '{"id":1}', size: 8, truncated: false } },
    ])
    expect(xhr.listenerCount()).toBe(0)
  })

  it.each([['error', 'network'], ['timeout', 'timeout'], ['abort', 'abort']])('%s vira network.error', (event, reason) => {
    const { messages, send } = setup()
    const xhr = send()
    xhr.dispatch(event)
    xhr.dispatch('loadend')
    expect(messages[1]).toMatchObject({ type: 'network.error', reason, method: 'GET', duration: 10 })
  })

  it.each([[10, 'timeout'], [11, 'network']])('um error com prazo de %i ms após 10 ms é %s', (timeout, reason) => {
    const { messages, send } = setup()
    const xhr = send()
    xhr.timeout = timeout
    xhr.dispatch('error')
    xhr.dispatch('loadend')
    expect(messages[1]).toMatchObject({ reason })
  })

  it('status 0 sem evento de erro é falha de rede', () => {
    const { messages, send } = setup()
    send().dispatch('loadend')
    expect(messages[1]).toMatchObject({ type: 'network.error', reason: 'network' })
  })

  it('reutilizar o mesmo XHR não acumula listeners', () => {
    const { messages, send } = setup()
    const xhr = send()
    xhr.reply(200)
    xhr.open('GET', 'https://api.test/y')
    xhr.send()
    xhr.reply(200)
    expect(messages.map((m) => m.id)).toEqual(['s-1', 's-1', 's-2', 's-2'])
  })

  it('ignora URLs e mascara headers dos dois lados', () => {
    const { Xhr, messages, send } = setup({ ignoreUrls: ['/saude', /\/interno\//g], redactHeaders: ['Authorization', 'X-A'] })
    send('GET', 'https://api.test/saude')
    send('GET', 'https://api.test/interno/1')
    send('GET', 'https://api.test/interno/2')
    expect(messages).toEqual([])
    const xhr = new Xhr()
    xhr.open('GET', 'https://api.test/x')
    xhr.setRequestHeader('authorization', 'segredo')
    xhr.send()
    xhr.reply(200)
    expect(messages[0].headers).toEqual([['authorization', '***']])
    expect(messages[1].headers).toContainEqual(['x-a', '***'])
    expect(xhr.requestHeaders).toEqual([['authorization', 'segredo']])
  })

  it('lê o blob textual depois, limitado', async () => {
    vi.stubGlobal('FileReader', class {
      result = ''
      onload: (() => void) | null = null
      readAsText(blob: Blob) {
        blob.text().then((text) => {
          this.result = text
          this.onload?.()
        })
      }
    })
    const { messages, send } = setup({ maxBodyBytes: 4 })
    const xhr = send()
    xhr.responseType = 'blob'
    xhr.response = new Blob(['abcdefghij'])
    xhr.status = 200
    xhr.rawHeaders = 'content-type: text/plain'
    xhr.dispatch('loadend')
    // O app reutiliza o XHR antes de a leitura terminar.
    xhr.status = 500
    await vi.waitFor(() => expect(messages).toHaveLength(2))
    expect(messages[1]).toMatchObject({ status: 200, duration: 10, body: { kind: 'text', text: 'abcd', size: 10, truncated: true } })
  })

  it('instalar de novo não envolve em dobro', () => {
    const first = setup()
    const wrapped = first.Xhr.prototype.send
    const second = setup({ session: 't' }, first.Xhr)
    expect(first.Xhr.prototype.send).toBe(wrapped)
    second.send()
    expect(first.messages).toEqual([])
    expect(second.messages).toHaveLength(1)
    // Desfazer a instalação antiga não afeta a atual.
    first.uninstall()
    second.send()
    expect(second.messages).toHaveLength(2)
  })

  it('uninstall restaura os métodos originais', () => {
    const Xhr = fakeXhrClass()
    const { open, send, setRequestHeader } = Xhr.prototype
    setup({}, Xhr).uninstall()
    expect(Xhr.prototype.open).toBe(open)
    expect(Xhr.prototype.send).toBe(send)
    expect(Xhr.prototype.setRequestHeader).toBe(setRequestHeader)
  })

  it('se outra ferramenta envolveu por cima, apenas para de capturar', () => {
    const { Xhr, messages, send, uninstall } = setup()
    const ours = Xhr.prototype.send
    Xhr.prototype.send = function (this: any, body?: unknown) {
      return ours.call(this, body)
    }
    uninstall()
    const xhr = send('GET', 'u', 'b')
    expect(xhr.sent).toEqual(['b'])
    expect(messages).toEqual([])
  })

  it('um erro do SDK não afeta a requisição', () => {
    const { send } = setup({ emit: () => { throw new Error('boom') } })
    const xhr = send('GET', 'u', 'b')
    expect(xhr.sent).toEqual(['b'])
    expect(() => xhr.reply(200)).not.toThrow()
  })

  it('repassa a exceção do send e registra a falha', () => {
    const Xhr = fakeXhrClass()
    Xhr.prototype.send = () => {
      throw new Error('estado inválido')
    }
    const { messages, send } = setup({}, Xhr)
    expect(() => send()).toThrow('estado inválido')
    expect(messages.map((m) => m.type)).toEqual(['network.request', 'network.error'])
  })
})
