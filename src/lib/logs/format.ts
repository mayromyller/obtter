import type { LogEntry, LogLevel } from './types'

export const LEVEL_LABEL: Record<LogLevel, string> = {
  verbose: 'verbose',
  debug: 'debug',
  info: 'info',
  warn: 'aviso',
  error: 'erro',
  fatal: 'fatal',
}

export const LEVEL_LETTER: Record<LogLevel, string> = {
  verbose: 'V',
  debug: 'D',
  info: 'I',
  warn: 'W',
  error: 'E',
  fatal: 'F',
}

/** Erro e fatal em vermelho, aviso em âmbar, o resto neutro. Sempre junto com o texto do nível. */
export function levelTone(level: LogLevel): 'bad' | 'warn' | 'muted' {
  if (level === 'error' || level === 'fatal') return 'bad'
  return level === 'warn' ? 'warn' : 'muted'
}

const pad = (value: number, width = 2) => String(value).padStart(width, '0')

/** HH:MM:SS.mmm, no horário local. */
export function formatTime(ms: number): string {
  const d = new Date(ms)
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}.${pad(d.getMilliseconds(), 3)}`
}

/** 15/12/2026, 14:32:11.822456 */
export function formatWhen(ms: number): string {
  const d = new Date(ms)
  const fraction = ms - Math.floor(ms)
  const micro = Math.min(999, Math.round(fraction * 1000))
  return `${pad(d.getDate())}/${pad(d.getMonth() + 1)}/${d.getFullYear()}, ${formatTime(ms)}${pad(micro, 3)}`
}

export function firstLine(message: string): string {
  const end = message.indexOf('\n')
  return end < 0 ? message : message.slice(0, end)
}

/** Linhas depois da primeira. */
export function extraLines(message: string): number {
  let count = 0
  for (let i = message.indexOf('\n'); i >= 0; i = message.indexOf('\n', i + 1)) count++
  return count
}

export function moreLabel(extra: number): string {
  return `+${extra} ${extra === 1 ? 'linha' : 'linhas'}`
}

/** "main (4127)" quando a thread é a principal do processo. */
export function threadLabel(entry: Pick<LogEntry, 'pid' | 'tid'>): string {
  if (entry.tid === null) return '—'
  return entry.tid === entry.pid ? `main (${entry.tid})` : String(entry.tid)
}

/** "pid 4127 · tid main"; vazio sem pid. */
export function idsLabel(entry: Pick<LogEntry, 'pid' | 'tid'>): string {
  if (entry.pid === null) return ''
  const tid = entry.tid === null ? '—' : entry.tid === entry.pid ? 'main' : String(entry.tid)
  return `pid ${entry.pid} · tid ${tid}`
}

/** A entrada no formato do logcat (threadtime), com o cabeçalho repetido em cada linha. */
export function logcatText(entry: LogEntry): string {
  const d = new Date(entry.time)
  const ids = `${String(entry.pid ?? '').padStart(5)} ${String(entry.tid ?? '').padStart(5)}`
  const header = `${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${formatTime(entry.time)} ${ids} ${LEVEL_LETTER[entry.level]} ${entry.tag}: `
  return entry.message
    .split('\n')
    .map((line) => header + line)
    .join('\n')
}

/** Uma linha por entrada, para o texto copiado para um agent. */
export function summaryLine(entry: LogEntry): string {
  const extra = extraLines(entry.message)
  return [
    `${formatTime(entry.time)} ${LEVEL_LABEL[entry.level]} [${entry.tag}] ${firstLine(entry.message)}`,
    extra ? ` (${moreLabel(extra)})` : '',
    entry.previousRun ? ' (execução anterior)' : '',
  ].join('')
}

export interface AgentContext {
  app: string
  devices: string
  port: number | null
  all: LogEntry[]
  shown: LogEntry[]
  /** A lista na tela tem busca, nível ou console.log oculto. */
  filtered: boolean
  selected: LogEntry | null
  dropped: number
}

/** Quantas linhas de cada lista entram no texto, das mais recentes. */
export const AGENT_LIMIT = 300

function recent(entries: LogEntry[]): string {
  const lines = entries.slice(-AGENT_LIMIT).map((entry) => `- ${summaryLine(entry)}`)
  if (entries.length > AGENT_LIMIT) lines.unshift(`(as últimas ${AGENT_LIMIT} de ${entries.length})`)
  return lines.join('\n') || 'Nenhum.'
}

/** Texto organizado para colar numa conversa com um agent. */
export function agentText(context: AgentContext): string {
  const { all, selected } = context
  const errors = all.filter((e) => e.level === 'error' || e.level === 'fatal')
  const warnings = all.filter((e) => e.level === 'warn')
  const notable = all.filter((e) => e.level === 'error' || e.level === 'fatal' || e.level === 'warn')
  const where = context.port === null ? '' : `, desktop na porta ${context.port}`
  return [
    '# Contexto do app (obtter, Native Logs)',
    `App: ${context.app}, ${context.devices}${where}`,
    '',
    '## Resumo',
    `${all.length} logs, ${errors.length} erro(s), ${warnings.length} aviso(s).` +
      (context.dropped ? ` ${context.dropped} linhas descartadas pelo app.` : ''),
    '',
    '## Erros e avisos',
    recent(notable),
    '',
    `## Logs na tela${context.filtered ? ' (filtrados)' : ''}`,
    recent(context.shown),
    '',
    '## Log selecionado',
    selected ? `${summaryLine(selected)}, pid ${selected.pid ?? '—'}, tid ${selected.tid ?? '—'}\n\n${selected.message}` : 'Nenhum.',
  ].join('\n')
}
