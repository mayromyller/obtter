// Converte os bodies do XMLHttpRequest para o protocolo, sem consumir nada do app.
import type { Body, FormField, Header } from '../protocol'
import { utf8Length, utf8Truncate } from '../utf8'

export function textBody(text: string, limit: number, size = utf8Length(text)): Body {
  const kept = utf8Truncate(text, limit)
  return { kind: 'text', text: kept, size, truncated: kept.length < text.length || size > limit }
}

const unreadable = (error: unknown): Body => ({
  kind: 'unreadable',
  reason: error instanceof Error ? error.message : String(error),
})

const binary = (contentType: string | undefined, size: number | undefined): Body => ({
  kind: 'binary',
  ...(contentType ? { contentType } : {}),
  ...(size === undefined ? {} : { size }),
})

/** Sem `Content-Type`, tenta como texto; o desktop reconhece binários. */
export function isTextual(contentType: string | undefined): boolean {
  if (!contentType) return true
  const type = contentType.split(';')[0]!.trim().toLowerCase()
  return (
    type.startsWith('text/') ||
    /[/+](json|xml)$/.test(type) ||
    /^application\/(javascript|x-www-form-urlencoded|graphql|x-ndjson)$/.test(type)
  )
}

export function headerValue(headers: Header[], name: string): string | undefined {
  return headers.find(([key]) => key.toLowerCase() === name)?.[1]
}

/** O `FormData` do React Native expõe `getParts`; o do navegador, `entries`. */
function formFields(form: any): FormField[] {
  if (typeof form.getParts === 'function') {
    return form.getParts().map((part: any): FormField => {
      const name = String(part.fieldName)
      if (typeof part.string === 'string') return { name, value: part.string }
      return {
        name,
        fileName: String(part.name ?? part.uri ?? 'arquivo'),
        ...(part.type ? { contentType: String(part.type) } : {}),
      }
    })
  }
  return [...form.entries()].map(([name, value]: [string, any]): FormField => {
    if (typeof value === 'string') return { name, value }
    return { name, fileName: value.name ?? 'arquivo', ...(value.type ? { contentType: value.type } : {}) }
  })
}

function limitFields(fields: FormField[], limit: number): Body {
  let left = limit
  let truncated = false
  const limited = fields.map((field) => {
    if (!('value' in field)) return field
    const value = utf8Truncate(field.value, left)
    truncated ||= value.length < field.value.length
    left -= utf8Length(value)
    return { name: field.name, value }
  })
  return { kind: 'form', fields: limited, truncated }
}

export function requestBody(body: unknown, headers: Header[], limit: number): Body | undefined {
  if (body === undefined || body === null) return undefined
  try {
    if (typeof body === 'string') return textBody(body, limit)
    const value = body as any
    if (typeof value.getParts === 'function' || (typeof FormData !== 'undefined' && value instanceof FormData)) {
      return limitFields(formFields(value), limit)
    }
    if (typeof URLSearchParams !== 'undefined' && value instanceof URLSearchParams) {
      return textBody(value.toString(), limit)
    }
    if (value instanceof ArrayBuffer || ArrayBuffer.isView(value)) {
      return binary(headerValue(headers, 'content-type'), value.byteLength)
    }
    if (typeof Blob !== 'undefined' && value instanceof Blob) {
      return binary(value.type || headerValue(headers, 'content-type'), value.size)
    }
    return unreadable('tipo de body desconhecido')
  } catch (error) {
    return unreadable(error)
  }
}

export interface ResponseSource {
  responseType: string
  response: unknown
  responseText?: string
}

function readBlob(blob: Blob, limit: number): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result ?? ''))
    reader.onerror = () => reject(reader.error ?? new Error('falha ao ler o blob'))
    // Lê só um pouco além do limite, para não duplicar respostas grandes na memória.
    reader.readAsText(blob.size > limit ? blob.slice(0, limit + 4) : blob)
  })
}

/** Só o caso `blob` textual é assíncrono. */
export function responseBody(
  xhr: ResponseSource,
  contentType: string | undefined,
  limit: number,
): Body | undefined | Promise<Body | undefined> {
  try {
    const type = xhr.responseType
    if (type === '' || type === 'text') {
      const text = xhr.responseText ?? ''
      if (!text) return undefined
      return isTextual(contentType) ? textBody(text, limit) : binary(contentType, undefined)
    }
    const response = xhr.response as any
    if (response === null || response === undefined) return undefined
    if (type === 'json') return textBody(JSON.stringify(response), limit)
    if (type === 'arraybuffer') return binary(contentType, response.byteLength)
    if (type === 'blob') {
      const size: number = response.size
      if (!size) return undefined
      if (!isTextual(contentType)) return binary(contentType, size)
      return readBlob(response, limit).then((text) => textBody(text, limit, size), unreadable)
    }
    return unreadable(`responseType "${type}" não suportado`)
  } catch (error) {
    return unreadable(error)
  }
}
