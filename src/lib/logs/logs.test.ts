import { describe, expect, it } from 'vitest'
import { applyListBatch } from '../shared/list'
import { osLabel } from '../shared/device'
import type { Device } from '../shared/types'
import { countAfter, findBySeq, viewLogs } from './filters'
import { AGENT_LIMIT, agentText, extraLines, firstLine, formatTime, formatWhen, idsLabel, logcatText, summaryLine, threadLabel } from './format'
import { emptyNotice, liveStatus } from './status'
import type { LogEntry } from './types'

const at = new Date(2026, 11, 15, 14, 32, 11, 822).getTime() + 0.456

function entry(extra: Partial<LogEntry> = {}): LogEntry {
  return { seq: 1, deviceId: 'a', time: at, level: 'info', tag: 'OkHttp', message: 'ok', pid: 4127, tid: 4127, truncated: false, previousRun: false, ...extra }
}

function device(extra: Partial<Device> = {}): Device {
  return {
    id: 'a', name: 'Pixel 7', platform: 'android', osVersion: '34', appName: 'Loja', sdk: 'react-native 0.3.0',
    connected: true, dropped: 0, nativeLogs: { capturing: true, reason: null }, logsDropped: 0, ...extra,
  }
}

const query = { deviceId: null, query: '', showConsole: false, level: 'all' as const }

describe('filtros dos logs', () => {
  const rows = [
    entry({ seq: 1, level: 'error', tag: 'ReactNative', message: 'Falhou\n\tat Loader' }),
    entry({ seq: 2, tag: 'ReactNativeJS', message: 'console.log do app' }),
    entry({ seq: 3, level: 'fatal', tag: 'AndroidRuntime', deviceId: 'b' }),
    entry({ seq: 4, level: 'verbose', tag: 'SoLoader', message: 'LOADER pronto' }),
    entry({ seq: 5, level: 'warn', tag: 'Glide' }),
  ]

  it('oculta o console.log por padrão e conta os chips depois da busca', () => {
    const view = viewLogs(rows, query)
    expect(view.shown.map((e) => e.seq)).toEqual([1, 3, 4, 5])
    expect(view.consoleCount).toBe(1)
    expect(view.visible).toBe(4)
    expect(view.counts).toEqual({ all: 4, error: 2, warn: 1, info: 0, debug: 1 })
    expect(viewLogs(rows, { ...query, showConsole: true }).shown).toHaveLength(5)
  })

  it('combina dispositivo, busca na tag e na mensagem e nível', () => {
    expect(viewLogs(rows, { ...query, query: 'loader' }).shown.map((e) => e.seq)).toEqual([1, 4])
    expect(viewLogs(rows, { ...query, query: 'glide' }).shown.map((e) => e.seq)).toEqual([5])
    expect(viewLogs(rows, { ...query, level: 'error' }).shown.map((e) => e.seq)).toEqual([1, 3])
    expect(viewLogs(rows, { ...query, level: 'debug' }).shown.map((e) => e.seq)).toEqual([4])
    const onlyA = viewLogs(rows, { ...query, deviceId: 'a', level: 'error' })
    expect(onlyA.shown.map((e) => e.seq)).toEqual([1])
    expect(onlyA.all).toHaveLength(4)
  })

  it('acha por seq e conta as novas depois de uma', () => {
    expect(findBySeq(rows, 4)?.tag).toBe('SoLoader')
    expect(findBySeq(rows, 9)).toBeNull()
    expect(countAfter(rows, 3)).toBe(2)
    expect(countAfter(rows, 5)).toBe(0)
  })
})

describe('formatação dos logs', () => {
  it('mostra a hora com milissegundos e o detalhe com microssegundos', () => {
    expect(formatTime(at)).toBe('14:32:11.822')
    expect(formatWhen(at)).toBe('15/12/2026, 14:32:11.822456')
  })

  it('separa a primeira linha e conta as outras', () => {
    expect(firstLine('a\nb\nc')).toBe('a')
    expect(extraLines('a\nb\nc')).toBe(2)
    expect(extraLines('só uma')).toBe(0)
  })

  it('descreve a thread e os ids', () => {
    expect(threadLabel(entry())).toBe('main (4127)')
    expect(threadLabel(entry({ tid: 4201 }))).toBe('4201')
    expect(threadLabel(entry({ tid: null }))).toBe('—')
    expect(idsLabel(entry({ tid: 4201 }))).toBe('pid 4127 · tid 4201')
    expect(idsLabel(entry({ pid: null }))).toBe('')
  })

  it('copia no formato do logcat, com o cabeçalho em cada linha', () => {
    expect(logcatText(entry({ level: 'error', tid: 4201, tag: 'ReactNative', message: 'Falhou\n\tat x' }))).toBe(
      '12-15 14:32:11.822  4127  4201 E ReactNative: Falhou\n12-15 14:32:11.822  4127  4201 E ReactNative: \tat x',
    )
  })

  it('monta o texto para um agent com resumo, erros, a tela e o selecionado', () => {
    const crash = entry({ seq: 2, level: 'fatal', tag: 'AndroidRuntime', message: 'FATAL\nboom', previousRun: true })
    const text = agentText({
      app: 'Loja', devices: 'Pixel 7 (Android 14)', port: 8552, all: [entry(), crash], shown: [crash],
      filtered: true, selected: crash, dropped: 3,
    })
    expect(text).toContain('App: Loja, Pixel 7 (Android 14), desktop na porta 8552')
    expect(text).toContain('2 logs, 1 erro(s), 0 aviso(s). 3 linhas descartadas pelo app.')
    expect(text).toContain('## Logs na tela (filtrados)')
    expect(text).toContain('- 14:32:11.822 fatal [AndroidRuntime] FATAL (+1 linha) (execução anterior)')
    expect(text.endsWith('pid 4127, tid 4127\n\nFATAL\nboom')).toBe(true)
    expect(summaryLine(entry())).toBe('14:32:11.822 info [OkHttp] ok')

    const many = Array.from({ length: AGENT_LIMIT + 5 }, (_, i) => entry({ seq: i, message: `linha ${i}` }))
    const long = agentText({ app: 'Loja', devices: 'x', port: null, all: many, shown: many, filtered: false, selected: null, dropped: 0 })
    expect(long).toContain(`(as últimas ${AGENT_LIMIT} de ${AGENT_LIMIT + 5})`)
    expect(long).not.toContain('linha 4\n')
    expect(long.endsWith('Nenhum.')).toBe(true)
  })

  it('mostra a versão do Android em vez do nível da API', () => {
    expect(osLabel(device())).toBe('Android 14')
    expect(osLabel(device({ osVersion: '99' }))).toBe('Android (API 99)')
    expect(osLabel(device({ platform: 'ios', osVersion: '18' }))).toBe('iOS 18')
  })
})

describe('estados dos logs', () => {
  const empty = viewLogs([], query)

  it('explica a lista vazia conforme o dispositivo', () => {
    expect(emptyNotice([], empty)?.title).toBe('Nenhum dispositivo conectado')
    expect(emptyNotice([device({ connected: false })], empty)?.title).toBe('Nenhum dispositivo conectado')
    expect(emptyNotice([device()], empty)?.title).toBe('Aguardando logs')
    const ios = device({ name: 'iPhone 15', platform: 'ios', nativeLogs: { capturing: false, reason: 'iOS não suportado.' } })
    expect(emptyNotice([ios], empty)).toMatchObject({ title: 'Logs nativos indisponíveis no iPhone 15', text: 'iOS não suportado.' })
    expect(emptyNotice([device({ nativeLogs: null })], empty)?.title).toBe('Este app não envia logs nativos')
  })

  it('distingue só console.log oculto de filtros sem resultado', () => {
    const consoleOnly = viewLogs([entry({ tag: 'ReactNativeJS' })], query)
    expect(emptyNotice([device()], consoleOnly)?.action).toBe('console')
    const filtered = viewLogs([entry()], { ...query, query: 'nada' })
    expect(emptyNotice([device()], filtered)?.action).toBe('filters')
    expect(emptyNotice([device()], viewLogs([entry()], query))).toBeNull()
  })

  it('resume a captura no cabeçalho', () => {
    expect(liveStatus([]).label).toBe('Nenhum dispositivo')
    expect(liveStatus([device()])).toMatchObject({ tone: 'ok', label: 'Ao vivo, Pixel 7 (Android 14)' })
    expect(liveStatus([device(), device({ id: 'b' })]).label).toBe('Ao vivo, 2 dispositivos')
    expect(liveStatus([device({ connected: false })])).toMatchObject({ tone: 'muted', label: 'Desconectado, Pixel 7' })
    expect(liveStatus([device({ nativeLogs: { capturing: false, reason: 'motivo' } })])).toMatchObject({ tone: 'warn', title: 'motivo' })
    expect(liveStatus([device({ nativeLogs: null })]).label).toBe('Sem logs nativos, Pixel 7 (Android 14)')
  })
})

describe('lotes de logs', () => {
  it('anexa no fim e tira as que saíram, sem reordenar', () => {
    const start = [entry({ seq: 1 }), entry({ seq: 2 }), entry({ seq: 3 })]
    const next = applyListBatch(start, { upserted: [entry({ seq: 4 }), entry({ seq: 5 })], removed: [1] }, false)
    expect(next.map((e) => e.seq)).toEqual([2, 3, 4, 5])
    expect(start.map((e) => e.seq)).toEqual([1, 2, 3])
    // Uma atualização no meio ainda passa pelo caminho geral.
    const updated = applyListBatch(next, { upserted: [entry({ seq: 3, tag: 'novo' }), entry({ seq: 6 })], removed: [] }, false)
    expect(updated.map((e) => [e.seq, e.tag])).toEqual([[2, 'OkHttp'], [3, 'novo'], [4, 'OkHttp'], [5, 'OkHttp'], [6, 'OkHttp']])
  })
})
