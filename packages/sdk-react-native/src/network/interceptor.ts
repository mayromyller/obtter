// Observa o XMLHttpRequest envolvendo métodos do protótipo. Nenhum erro daqui
// pode chegar ao app, e o app recebe exatamente o que receberia sem o SDK.
import type { FailureReason, Header, NetworkMessage } from '../protocol'
import { headerValue, requestBody, responseBody } from './body'

export interface InterceptorOptions {
  emit: (message: NetworkMessage) => void
  /** Prefixo que torna o id único entre carregamentos do app. */
  session: string
  maxBodyBytes: number
  ignoreUrls: (string | RegExp)[]
  redactHeaders: string[]
  now?: () => number
}

interface Meta {
  method: string
  url: string
  headers: Header[]
}

interface State {
  options: InterceptorOptions | null
  sequence: number
  open: Function
  send: Function
  setRequestHeader: Function
  wrappers: Function[]
}

const STATE = '__obtterState'
const META = '__obtterMeta'

export function install(target: { prototype: any }, options: InterceptorOptions): () => void {
  const proto = target.prototype
  // O estado fica no protótipo para sobreviver ao Fast Refresh sem envolver em dobro.
  const state: State = proto[STATE] ?? patch(proto)
  state.options = options
  return () => {
    if (state.options !== options) return
    state.options = null
    const [open, send, setRequestHeader] = state.wrappers
    // Se outra ferramenta envolveu por cima, os wrappers ficam, apenas repassando.
    if (proto.open !== open || proto.send !== send || proto.setRequestHeader !== setRequestHeader) return
    Object.assign(proto, { open: state.open, send: state.send, setRequestHeader: state.setRequestHeader })
    delete proto[STATE]
  }
}

function patch(proto: any): State {
  const state: State = {
    options: null,
    sequence: 0,
    open: proto.open,
    send: proto.send,
    setRequestHeader: proto.setRequestHeader,
    wrappers: [],
  }

  proto.open = function (this: any, method: string, url: unknown, ...rest: unknown[]) {
    const result = state.open.call(this, method, url, ...rest)
    guard(() => {
      this[META] = state.options ? { method: String(method).toUpperCase(), url: String(url), headers: [] } : undefined
    })
    return result
  }

  proto.setRequestHeader = function (this: any, name: string, value: string) {
    const result = state.setRequestHeader.call(this, name, value)
    guard(() => addHeader(this[META], String(name), String(value)))
    return result
  }

  proto.send = function (this: any, body?: unknown) {
    const fail = guard(() => observe(state, this, body))
    try {
      return state.send.apply(this, arguments)
    } catch (error) {
      fail?.()
      throw error
    }
  }

  state.wrappers = [proto.open, proto.send, proto.setRequestHeader]
  proto[STATE] = state
  return state
}

function guard<T>(run: () => T): T | undefined {
  try {
    return run()
  } catch {
    return undefined
  }
}

/** O XHR junta headers repetidos em um só valor. */
function addHeader(meta: Meta | undefined, name: string, value: string): void {
  if (!meta) return
  const existing = meta.headers.find(([key]) => key.toLowerCase() === name.toLowerCase())
  if (existing) existing[1] += `, ${value}`
  else meta.headers.push([name, value])
}

function isIgnored(url: string, patterns: (string | RegExp)[]): boolean {
  return patterns.some((pattern) => {
    if (typeof pattern === 'string') return url.includes(pattern)
    pattern.lastIndex = 0
    return pattern.test(url)
  })
}

function redact(headers: Header[], names: string[]): Header[] {
  if (!names.length) return headers
  const hidden = new Set(names.map((name) => name.toLowerCase()))
  return headers.map(([name, value]) => [name, hidden.has(name.toLowerCase()) ? '***' : value])
}

function parseHeaders(raw: string | null): Header[] {
  return (raw ?? '')
    .split(/\r?\n/)
    .filter((line) => line.includes(':'))
    .map((line) => {
      const colon = line.indexOf(':')
      return [line.slice(0, colon).trim(), line.slice(colon + 1).trim()]
    })
}

/** Emite o evento da requisição e escuta o desfecho. Retorna o aviso de falha no envio. */
function observe(state: State, xhr: any, body: unknown): (() => void) | undefined {
  const options = state.options
  const meta: Meta | undefined = xhr[META]
  if (!options || !meta || isIgnored(meta.url, options.ignoreUrls)) return undefined

  const now = options.now ?? Date.now
  const id = `${options.session}-${++state.sequence}`
  const started = now()
  const ref = { id, method: meta.method }
  options.emit({
    type: 'network.request',
    ...ref,
    time: started,
    url: meta.url,
    headers: redact(meta.headers, options.redactHeaders),
    ...optional(requestBody(body, meta.headers, options.maxBodyBytes)),
  })

  let reason: FailureReason | null = null
  const finish = () => {
    const time = now()
    return { ...ref, time, duration: time - started }
  }
  const fail = (why: FailureReason) => {
    const timing = finish()
    // No Android, o React Native avisa o estouro de `xhr.timeout` como `error`.
    const expired = why === 'network' && xhr.timeout > 0 && timing.duration >= xhr.timeout
    options.emit({ type: 'network.error', ...timing, url: meta.url, reason: expired ? 'timeout' : why })
  }

  const listeners: [string, () => void][] = [
    ['abort', () => (reason = 'abort')],
    ['timeout', () => (reason = 'timeout')],
    ['error', () => (reason = 'network')],
    ['loadend', () => {
      remove()
      guard(() => {
        // Status 0 sem evento de erro também significa que não houve resposta.
        if (reason || !xhr.status) return fail(reason ?? 'network')
        respond(options, xhr, meta, finish())
      })
    }],
  ]
  const remove = () => listeners.forEach(([name, listener]) => xhr.removeEventListener(name, listener))
  listeners.forEach(([name, listener]) => xhr.addEventListener(name, listener))

  return () => {
    remove()
    guard(() => fail('network'))
  }
}

const optional = <T>(body: T | undefined) => (body === undefined ? {} : { body })

function respond(
  options: InterceptorOptions,
  xhr: any,
  meta: Meta,
  timing: { id: string; method: string; time: number; duration: number },
): void {
  // Tudo é lido agora: o app pode reutilizar o XHR antes de o blob terminar.
  const headers = parseHeaders(xhr.getAllResponseHeaders())
  const message = {
    type: 'network.response' as const,
    ...timing,
    url: String(xhr.responseURL || meta.url),
    status: xhr.status as number,
    headers: redact(headers, options.redactHeaders),
  }
  const send = (body: ReturnType<typeof requestBody>) => guard(() => options.emit({ ...message, ...optional(body) }))
  const body = responseBody(xhr, headerValue(headers, 'content-type'), options.maxBodyBytes)
  if (body instanceof Promise) body.then(send)
  else send(body)
}
