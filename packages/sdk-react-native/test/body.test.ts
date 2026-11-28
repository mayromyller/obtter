import { describe, expect, it } from 'vitest'
import { requestBody, responseBody, textBody } from '../src/network/body'
import { utf8Length, utf8Truncate } from '../src/utf8'

describe('utf8', () => {
  it('conta bytes e corta sem partir caracteres', () => {
    const text = 'aá€😀'
    expect(utf8Length(text)).toBe(new TextEncoder().encode(text).length)
    expect(utf8Truncate(text, 3)).toBe('aá')
    expect(utf8Truncate(text, 9)).toBe('aá€')
    expect(utf8Truncate(text, 10)).toBe(text)
  })
})

describe('body da requisição', () => {
  it('trata texto, truncamento e ausência', () => {
    expect(requestBody(null, [], 10)).toBeUndefined()
    expect(requestBody('ááááá', [], 5)).toEqual({ kind: 'text', text: 'áá', size: 10, truncated: true })
    expect(requestBody(new URLSearchParams({ a: '1 2' }), [], 100)).toEqual(textBody('a=1+2', 100))
  })

  it('lê o FormData do React Native sem o conteúdo dos arquivos', () => {
    const form = {
      getParts: () => [
        { fieldName: 'legenda', string: 'perfil', headers: {} },
        { fieldName: 'foto', uri: 'file:///x/eu.png', name: 'eu.png', type: 'image/png' },
      ],
    }
    expect(requestBody(form, [], 100)).toEqual({
      kind: 'form', truncated: false,
      fields: [{ name: 'legenda', value: 'perfil' }, { name: 'foto', fileName: 'eu.png', contentType: 'image/png' }],
    })
  })

  it('lê o FormData padrão e limita os valores', () => {
    const form = new FormData()
    form.append('a', '1234')
    form.append('b', '5678')
    expect(requestBody(form, [], 6)).toEqual({
      kind: 'form', truncated: true, fields: [{ name: 'a', value: '1234' }, { name: 'b', value: '56' }],
    })
  })

  it('de binários envia só tipo e tamanho', () => {
    expect(requestBody(new Uint8Array(4), [['Content-Type', 'x/y']], 100)).toEqual({ kind: 'binary', contentType: 'x/y', size: 4 })
    expect(requestBody(new Blob(['abc'], { type: 'image/png' }), [], 100)).toEqual({ kind: 'binary', contentType: 'image/png', size: 3 })
  })

  it('marca o que não reconhece, sem lançar', () => {
    expect(requestBody({ qualquer: 1 }, [], 100)?.kind).toBe('unreadable')
    const broken = { getParts: () => { throw new Error('quebrado') } }
    expect(requestBody(broken, [], 100)).toEqual({ kind: 'unreadable', reason: 'quebrado' })
  })
})

describe('body da resposta', () => {
  const xhr = (responseType: string, response: unknown) => ({
    responseType, response, responseText: typeof response === 'string' ? response : '',
  })

  it('texto, json e arraybuffer', () => {
    expect(responseBody(xhr('', '{}'), 'application/json', 100)).toEqual(textBody('{}', 100))
    expect(responseBody(xhr('', 'PNG'), 'image/png', 100)).toEqual({ kind: 'binary', contentType: 'image/png' })
    expect(responseBody(xhr('', ''), 'text/plain', 100)).toBeUndefined()
    expect(responseBody(xhr('json', { a: 1 }), undefined, 100)).toEqual(textBody('{"a":1}', 100))
    expect(responseBody(xhr('arraybuffer', new ArrayBuffer(8)), 'x/y', 100)).toEqual({ kind: 'binary', contentType: 'x/y', size: 8 })
    expect(responseBody(xhr('document', {}), undefined, 100)).toMatchObject({ kind: 'unreadable' })
  })

  it('não lê o texto quando o responseType o proíbe', () => {
    const guarded = {
      responseType: 'json', response: [1],
      get responseText(): string { throw new Error('InvalidStateError') },
    }
    expect(responseBody(guarded, undefined, 100)).toEqual(textBody('[1]', 100))
  })

  it('blob binário não é lido', () => {
    expect(responseBody(xhr('blob', new Blob(['abc'])), 'image/png', 100)).toEqual({ kind: 'binary', contentType: 'image/png', size: 3 })
  })
})
