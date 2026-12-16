import { CLOSE_UNSUPPORTED_VERSION, type Message } from './protocol'
import { utf8Length } from './utf8'

export interface Socket {
  readyState: number
  send(data: string): void
  close(): void
  onopen: (() => void) | null
  onclose: ((event: { code?: number; reason?: string }) => void) | null
  onerror: (() => void) | null
}

export interface ConnectionOptions {
  url: string
  hello: Message
  createSocket: (url: string) => Socket
  warn?: (message: string) => void
  /** Avisado quando a conexão abre (depois do `hello` e da fila) e quando cai. */
  onOpenChange?: (open: boolean) => void
  maxQueued?: number
  maxQueuedBytes?: number
}

const OPEN = 1
const FIRST_DELAY = 500
const MAX_DELAY = 5000

/** WebSocket que reconecta indefinidamente e guarda eventos enquanto isso. */
export class Connection {
  private socket: Socket | null = null
  private queue: { data: string; bytes: number }[] = []
  private queuedBytes = 0
  private dropped = 0
  private delay = FIRST_DELAY
  private timer: ReturnType<typeof setTimeout> | undefined
  private closed = false
  private opened = false
  private readonly maxQueued: number
  private readonly maxQueuedBytes: number

  constructor(private readonly options: ConnectionOptions) {
    this.maxQueued = options.maxQueued ?? 500
    this.maxQueuedBytes = options.maxQueuedBytes ?? 10 * 1024 * 1024
    this.open()
  }

  send(message: Message): void {
    if (this.closed) return
    const data = JSON.stringify(message)
    if (this.socket?.readyState === OPEN && this.transmit(data)) return
    this.enqueue(data)
  }

  /** Envia só com a conexão aberta. Nunca vai para a fila nem conta como descarte. */
  sendLive(message: Message): boolean {
    if (this.closed || this.socket?.readyState !== OPEN) return false
    return this.transmit(JSON.stringify(message))
  }

  close(): void {
    this.closed = true
    clearTimeout(this.timer)
    this.queue = []
    this.queuedBytes = 0
    this.release()
    this.setOpened(false)
  }

  private setOpened(opened: boolean): void {
    if (this.opened === opened) return
    this.opened = opened
    this.options.onOpenChange?.(opened)
  }

  private open(): void {
    let socket: Socket
    try {
      socket = this.options.createSocket(this.options.url)
    } catch {
      this.retry()
      return
    }
    this.socket = socket
    socket.onopen = () => {
      this.delay = FIRST_DELAY
      this.flush()
      this.setOpened(true)
    }
    // O erro é sempre seguido de `onclose`.
    socket.onerror = () => {}
    socket.onclose = (event) => {
      if (this.socket !== socket) return
      this.socket = null
      this.setOpened(false)
      if (event?.code === CLOSE_UNSUPPORTED_VERSION) {
        this.options.warn?.(`obtter: ${event.reason || 'versão do protocolo não suportada'}`)
        this.close()
        return
      }
      this.retry()
    }
  }

  private release(): void {
    const socket = this.socket
    this.socket = null
    if (!socket) return
    socket.onopen = socket.onclose = null
    try {
      socket.close()
    } catch {
      // Nada a fazer: o socket já não será usado.
    }
  }

  private retry(): void {
    if (this.closed) return
    clearTimeout(this.timer)
    this.timer = setTimeout(() => this.open(), this.delay)
    this.delay = Math.min(this.delay * 2, MAX_DELAY)
  }

  private transmit(data: string): boolean {
    try {
      this.socket!.send(data)
      return true
    } catch {
      return false
    }
  }

  private flush(): void {
    if (!this.transmit(JSON.stringify(this.options.hello))) return
    if (this.dropped && this.transmit(JSON.stringify({ type: 'dropped', count: this.dropped }))) {
      this.dropped = 0
    }
    while (this.queue.length) {
      const next = this.queue[0]!
      if (!this.transmit(next.data)) return
      this.queue.shift()
      this.queuedBytes -= next.bytes
    }
  }

  private enqueue(data: string): void {
    const bytes = utf8Length(data)
    this.queue.push({ data, bytes })
    this.queuedBytes += bytes
    while (this.queue.length > this.maxQueued || this.queuedBytes > this.maxQueuedBytes) {
      this.queuedBytes -= this.queue.shift()!.bytes
      this.dropped++
    }
  }
}
