import { describe, expect, it } from 'vitest'
import { LogGrouper, MAX_MESSAGE, parseLine } from '../src/logs/logcat'
import { logcatLine as line } from './fakes'

const T = '1764300000.123456'

describe('linha do logcat', () => {
  it('lê hora com microssegundos, pid, tid, nível, tag e mensagem', () => {
    const parsed = parseLine(line(T, 4280, 'I', 'ReactNativeJS', 'Running "Loja": ok'))!
    expect(parsed).toMatchObject({ pid: 4242, tid: 4280, level: 'info', tag: 'ReactNativeJS', message: 'Running "Loja": ok' })
    expect(parsed.time).toBeCloseTo(1764300000123.456, 3)
  })

  it('aceita hora em milissegundos, tag com dois-pontos e mensagem vazia', () => {
    expect(parseLine(line('1764300000.120', 1, 'W', 'OkHttp', 'x'))).toMatchObject({ tag: 'OkHttp', time: 1764300000120 })
    expect(parseLine('1764300000.120  4242  4242 E unknown:ReactNative: falhou: 404')).toMatchObject({
      tag: 'unknown:ReactNative',
      message: 'falhou: 404',
    })
    expect(parseLine('1764300000.120  4242  4242 D Tag com espaço: oi')).toMatchObject({ tag: 'Tag com espaço', message: 'oi' })
    expect(parseLine('1764300000.120  4242  4242 D Vazio   : ')?.message).toBe('')
    expect(parseLine('1764300000.120  4242  4242 D Vazio   :')?.message).toBe('')
  })

  it('converte os níveis do logcat', () => {
    const levels = ['V', 'D', 'I', 'W', 'E', 'F', 'A'].map((level) => parseLine(line(T, 1, level, 'T', 'm'))!.level)
    expect(levels).toEqual(['verbose', 'debug', 'info', 'warn', 'error', 'fatal', 'fatal'])
  })

  it('recusa o que não é uma linha de log', () => {
    expect(parseLine('--------- beginning of main')).toBeNull()
    expect(parseLine('qualquer coisa')).toBeNull()
  })
})

describe('agrupamento', () => {
  const now = () => 99

  it('junta as linhas de uma mesma chamada de log, como uma pilha', () => {
    const grouper = new LogGrouper(now)
    const done = grouper.push([
      line(T, 7, 'E', 'ReactNative', 'Failed to load image'),
      line(T, 7, 'E', 'ReactNative', 'java.io.IOException: HTTP 404'),
      line(T, 7, 'E', 'ReactNative', '\tat Loader.fetch(Loader.java:112)'),
      line(T, 7, 'I', 'Outra', 'depois'),
    ])
    expect(done).toEqual([
      {
        time: expect.closeTo(1764300000123.456, 3), level: 'error', tag: 'ReactNative', pid: 4242, tid: 7,
        message: 'Failed to load image\njava.io.IOException: HTTP 404\n\tat Loader.fetch(Loader.java:112)',
      },
    ])
    expect(grouper.flush()[0]).toMatchObject({ tag: 'Outra', message: 'depois' })
  })

  it('separa chamadas diferentes, mesmo no mesmo instante', () => {
    const grouper = new LogGrouper(now)
    grouper.push([line(T, 7, 'I', 'A', '1'), line(T, 8, 'I', 'A', '2'), line(T, 8, 'W', 'A', '3'), line(T, 8, 'W', 'B', '4')])
    expect(grouper.flush()).toHaveLength(1)
    const all = new LogGrouper(now)
    const done = all.push([line(T, 7, 'I', 'A', '1'), line(T, 8, 'I', 'A', '2'), line(T, 8, 'W', 'A', '3'), line(T, 8, 'W', 'B', '4')])
    expect([...done, ...all.flush()].map((e) => e.message)).toEqual(['1', '2', '3', '4'])
  })

  it('ignora separadores e cola uma linha sem cabeçalho na anterior', () => {
    const grouper = new LogGrouper(now)
    grouper.push(['--------- beginning of main', line(T, 1, 'I', 'A', 'início'), 'continuação solta'])
    expect(grouper.flush()).toEqual([expect.objectContaining({ message: 'início\ncontinuação solta' })])
    grouper.push(['sem cabeçalho nenhum'])
    expect(grouper.flush()).toEqual([{ time: 99, level: 'info', tag: '', message: 'sem cabeçalho nenhum' }])
  })

  it('segura a última entrada até a próxima leitura, para não partir uma pilha', () => {
    const grouper = new LogGrouper(now)
    expect(grouper.push([line(T, 1, 'E', 'A', 'erro')])).toEqual([])
    expect(grouper.push([line(T, 1, 'E', 'A', '\tat x')])).toEqual([])
    expect(grouper.flush()[0]!.message).toBe('erro\n\tat x')
    expect(grouper.flush()).toEqual([])
  })

  it('corta mensagens enormes sem continuar acumulando', () => {
    const grouper = new LogGrouper(now)
    grouper.push([line(T, 1, 'D', 'A', 'x'.repeat(MAX_MESSAGE - 1) + '😀'), line(T, 1, 'D', 'A', 'mais')])
    const [entry] = grouper.flush()
    expect(entry!.truncated).toBe(true)
    expect(entry!.message).toHaveLength(MAX_MESSAGE - 1)
    expect(entry!.message.endsWith('x')).toBe(true)
  })
})
