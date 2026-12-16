// Interpreta as linhas de `logcat -v threadtime -v epoch [-v usec]` e junta as que vieram da
// mesma chamada de log. O logcat repete o cabeçalho (hora, pid, tid, nível, tag) em cada linha de
// uma mensagem com quebras, como a pilha de `Log.e(tag, msg, throwable)`.
import type { LogEntry, LogLevel } from '../protocol'

/** O desktop também limita; aqui evita montar textos enormes dentro do app. */
export const MAX_MESSAGE = 32 * 1024

//   1764300000.123456  4242  4280 I ReactNativeJS: texto
const LINE = /^\s*(\d+)\.(\d+)\s+(\d+)\s+(\d+)\s+([VDIWEFA])\s(.*?)\s*:(?: (.*))?$/
const SEPARATOR = /^-{9} (beginning of|switch to) /

const LEVELS: Record<string, LogLevel> = {
  V: 'verbose',
  D: 'debug',
  I: 'info',
  W: 'warn',
  E: 'error',
  F: 'fatal',
  A: 'fatal',
}

export interface ParsedLine {
  /** Igual para todas as linhas de uma mesma chamada de log. */
  key: string
  /** Relógio do aparelho, em ms, com fração. */
  time: number
  pid: number
  tid: number
  level: LogLevel
  tag: string
  message: string
}

export function parseLine(line: string): ParsedLine | null {
  const match = LINE.exec(line)
  if (!match) return null
  const [, seconds, fraction, pid, tid, level, tag, message = ''] = match as unknown as string[]
  return {
    key: `${seconds}.${fraction} ${pid} ${tid} ${level} ${tag}`,
    time: Number(seconds) * 1000 + Number(`0.${fraction}`) * 1000,
    pid: Number(pid),
    tid: Number(tid),
    level: LEVELS[level!]!,
    tag: tag!,
    message,
  }
}

type Open = LogEntry & { key: string | null }

/** Junta as linhas em entradas. Uma instância por fluxo de linhas. */
export class LogGrouper {
  private open: Open | null = null

  constructor(private readonly now: () => number) {}

  /** Devolve as entradas completas. A última fica aberta: a continuação dela pode vir na próxima leitura. */
  push(lines: string[]): LogEntry[] {
    const done: LogEntry[] = []
    for (const line of lines) {
      if (SEPARATOR.test(line)) continue
      const parsed = parseLine(line)
      const open = this.open
      if (open && (parsed ? parsed.key === open.key : true)) {
        append(open, parsed ? parsed.message : line)
        continue
      }
      if (open) done.push(close(open))
      this.open = parsed
        ? {
            key: parsed.key,
            time: parsed.time,
            level: parsed.level,
            tag: parsed.tag,
            message: '',
            pid: parsed.pid,
            tid: parsed.tid,
          }
        : // Sem cabeçalho e sem entrada anterior: vale a hora da leitura.
          { key: null, time: this.now(), level: 'info', tag: '', message: '' }
      setMessage(this.open, parsed ? parsed.message : line)
    }
    return done
  }

  /** Fecha a entrada aberta. */
  flush(): LogEntry[] {
    const open = this.open
    this.open = null
    return open ? [close(open)] : []
  }
}

function append(entry: Open, text: string): void {
  if (!entry.truncated) setMessage(entry, `${entry.message}\n${text}`)
}

function setMessage(entry: Open, message: string): void {
  if (message.length <= MAX_MESSAGE) {
    entry.message = message
    return
  }
  let end = MAX_MESSAGE
  // Não separa um par substituto (emoji e outros caracteres fora do plano básico).
  const code = message.charCodeAt(end)
  if (code >= 0xdc00 && code <= 0xdfff) end--
  entry.message = message.slice(0, end)
  entry.truncated = true
}

function close(entry: Open): LogEntry {
  const { key: _key, ...rest } = entry
  return rest
}
