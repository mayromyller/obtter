import type { Socket } from '../src/connection'

export class FakeSocket implements Socket {
  readyState = 0
  sent: any[] = []
  closed = false
  onopen: Socket['onopen'] = null
  onclose: Socket['onclose'] = null
  onerror: Socket['onerror'] = null
  send(data: string) {
    this.sent.push(JSON.parse(data))
  }
  close() {
    this.closed = true
  }
  open() {
    this.readyState = 1
    this.onopen?.()
  }
  drop(code?: number, reason?: string) {
    this.readyState = 3
    this.onclose?.({ code, reason })
  }
}

/** Uma classe nova por teste, porque o SDK modifica o protótipo. */
export function fakeXhrClass() {
  return class FakeXhr {
    responseType = ''
    response: unknown = ''
    responseText = ''
    responseURL = ''
    status = 0
    timeout = 0
    sent: unknown[] = []
    opened: unknown[] = []
    requestHeaders: [string, string][] = []
    rawHeaders = ''
    private listeners = new Map<string, Set<() => void>>()

    open(...args: unknown[]) {
      this.opened = args
    }
    setRequestHeader(name: string, value: string) {
      this.requestHeaders.push([name, value])
    }
    send(body?: unknown) {
      this.sent.push(body)
    }
    getAllResponseHeaders() {
      return this.rawHeaders
    }
    addEventListener(name: string, listener: () => void) {
      if (!this.listeners.has(name)) this.listeners.set(name, new Set())
      this.listeners.get(name)!.add(listener)
    }
    removeEventListener(name: string, listener: () => void) {
      this.listeners.get(name)?.delete(listener)
    }
    dispatch(name: string) {
      for (const listener of [...(this.listeners.get(name) ?? [])]) listener()
    }
    listenerCount() {
      return [...this.listeners.values()].reduce((total, set) => total + set.size, 0)
    }
    reply(status: number, text = '', contentType = 'application/json') {
      this.status = status
      this.responseText = text
      this.response = text
      this.rawHeaders = `content-type: ${contentType}\r\nx-a: 1:2\r\n`
      this.dispatch('load')
      this.dispatch('loadend')
    }
  }
}
