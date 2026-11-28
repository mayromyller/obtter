import { formatBody } from './format'
import type { Body, FormField } from './types'

export function fieldText({ value, fileName, contentType }: FormField): string {
  if (fileName === undefined) return value ?? ''
  return `arquivo ${fileName}${contentType ? ` (${contentType})` : ''}`
}

/** Texto para a área de transferência, ou `null` quando não há conteúdo a copiar. */
export function bodyText(body: Body): string | null {
  if (body.kind === 'form') return body.fields.map((f) => `${f.name}=${fieldText(f)}`).join('\n')
  if (body.kind !== 'text') return null
  const formatted = formatBody(body.text)
  return formatted.kind === 'binary' ? body.text : formatted.text
}
