import { execFileSync } from 'node:child_process'
import { describe, expect, it } from 'vitest'
import { applyListBatch } from '../shared/list'
import { bodyText } from './body'
import { buildCurl, curlOmissions } from './curl'
import { filterRows, statusBucket, type Filters } from './filters'
import { formatBody, formatJson } from './format'
import type { NetworkSummary } from './types'

const row = (extra: Partial<NetworkSummary>): NetworkSummary => ({
  seq: 1, deviceId: 'a', method: 'GET', url: 'https://api.test/Users', state: 'completed',
  status: 200, failure: null, duration: 10, startedAt: 0, ...extra,
})
const all: Filters = { deviceId: null, query: '', methods: [], statuses: [] }

describe('filtros', () => {
  it('separa falha, pendente e interrompida das faixas de status', () => {
    expect(statusBucket(row({ state: 'failed', status: 0 }))).toBe('falha')
    expect(statusBucket(row({ state: 'pending', status: null }))).toBe('pendente')
    expect(statusBucket(row({ state: 'interrupted', status: null }))).toBe('interrompida')
    expect(statusBucket(row({ status: 404 }))).toBe('4xx')
  })

  it('combina dispositivo, busca, método e status', () => {
    const rows = [
      row({ seq: 1 }),
      row({ seq: 2, method: 'PROPFIND' }),
      row({ seq: 3, deviceId: 'b', status: 500 }),
      row({ seq: 4, state: 'failed', status: 0 }),
    ]
    const ids = (filters: Partial<Filters>) =>
      filterRows(rows, { ...all, ...filters }).map((r) => r.seq)
    expect(ids({ query: 'users' })).toEqual([1, 2, 3, 4])
    expect(ids({ methods: ['outros'] })).toEqual([2])
    expect(ids({ statuses: ['2xx'] })).toEqual([1, 2])
    expect(ids({ statuses: ['falha', '5xx'] })).toEqual([3, 4])
    expect(ids({ deviceId: 'b' })).toEqual([3])
  })
})

describe('lotes', () => {
  it('insere, atualiza, remove e substitui no reset', () => {
    const start = [row({ seq: 1 }), row({ seq: 2 })]
    const next = applyListBatch(start, { upserted: [row({ seq: 2, status: 500 }), row({ seq: 3 })], removed: [1] }, false)
    expect(next.map((r) => [r.seq, r.status])).toEqual([[2, 500], [3, 200]])
    expect(applyListBatch(next, { upserted: [], removed: [] }, true)).toEqual([])
  })
})

describe('cURL', () => {
  const body = (text: string) => ({ kind: 'text' as const, text, size: text.length, truncated: false })

  /** Executa o comando num shell trocando `curl` por uma função que lista os argumentos. */
  const argsOf = (command: string) =>
    execFileSync('sh', ['-c', `curl() { for a in "$@"; do printf '%s\\0' "$a"; done; }\n${command}`])
      .toString()
      .split('\0')
      .slice(0, -1)

  it('preserva aspas, quebras de linha e metacaracteres', () => {
    const text = `it's\numa "linha" $(echo x) \`y\``
    const args = argsOf(buildCurl({
      method: 'POST', url: "https://api.test/a?q='1'&b=[2]",
      requestHeaders: [['X-A', "o'k"], ['X-Empty', '']], requestBody: body(text),
    }))
    expect(args).toEqual([
      '--globoff', '--request', 'POST', '--url', "https://api.test/a?q='1'&b=[2]",
      '--header', "X-A: o'k", '--header', 'X-Empty;', '--data-raw', text,
    ])
  })

  it('envia campos de form sem interpretar e omite arquivos', () => {
    const request = {
      method: 'POST', url: 'u',
      requestHeaders: [['Content-Type', 'multipart/form-data; boundary=x']] as [string, string][],
      requestBody: {
        kind: 'form' as const, truncated: false,
        fields: [{ name: 'a', value: '@/etc/passwd' }, { name: 'foto', fileName: '/etc/passwd' }],
      },
    }
    expect(argsOf(buildCurl(request))).toEqual([
      '--globoff', '--request', 'POST', '--url', 'u', '--form-string', 'a=@/etc/passwd',
    ])
    expect(curlOmissions(request.requestBody)).toBe('os arquivos')
    expect(bodyText(request.requestBody)).toBe('a=@/etc/passwd\nfoto=arquivo /etc/passwd')
  })

  it('não inventa dados para um body binário', () => {
    const requestBody = { kind: 'binary' as const, size: 3 }
    expect(buildCurl({ method: 'PUT', url: 'u', requestHeaders: [], requestBody })).not.toContain('--data')
    expect(curlOmissions(requestBody)).toBe('o body')
    expect(bodyText(requestBody)).toBeNull()
  })

  it('não deixa o body virar leitura de arquivo nem acrescenta dados vazios', () => {
    expect(buildCurl({ method: 'POST', url: 'u', requestHeaders: [], requestBody: body('@/etc/passwd') }))
      .toContain("--data-raw '@/etc/passwd'")
    const plain = buildCurl({ method: 'GET', url: 'u', requestHeaders: [['@x', 'y']], requestBody: null })
    expect(argsOf(plain)).toEqual(['--globoff', '--url', 'u'])
    expect(buildCurl({ method: 'HEAD', url: 'u', requestHeaders: [], requestBody: null })).toContain('--head')
  })
})

describe('formatação', () => {
  it('indenta sem alterar números grandes nem strings com pontuação', () => {
    const { text } = formatJson('{"id":12345678901234567890,"s":"a,{b}:\\"c","v":[],"o":{},"n":null}')
    expect(text).toBe('{\n  "id": 12345678901234567890,\n  "s": "a,{b}:\\"c",\n  "v": [],\n  "o": {},\n  "n": null\n}')
  })

  it('reconhece JSON, texto e binário', () => {
    expect(formatBody('[1]').kind).toBe('json')
    expect(formatBody('<html>').kind).toBe('text')
    expect(formatBody('\u0000\u0001PNG�').kind).toBe('binary')
  })
})
