import type { Body, NetworkDetail } from './types'

function quote(value: string): string {
  return `'${value.replace(/'/g, "'\\''")}'`
}

type Request = Pick<NetworkDetail, 'method' | 'url' | 'requestHeaders' | 'requestBody'>

/** O que o cURL não consegue reproduzir, para avisar quem copiou. */
export function curlOmissions(body: Body | null): string | null {
  if (body?.kind === 'binary' || body?.kind === 'unreadable') return 'o body'
  if (body?.kind === 'form' && body.fields.some((f) => f.fileName !== undefined)) return 'os arquivos'
  return null
}

/**
 * Os valores vêm do app inspecionado, então nada pode ser interpretado pelo curl:
 * `--data-raw` e `--form-string` não leem arquivos com `@`, e `--url` impede que
 * a URL vire opção. Arquivos de um form são omitidos pelo mesmo motivo.
 */
export function buildCurl({ method, url, requestHeaders, requestBody }: Request): string {
  const parts = ['curl --globoff']
  const verb = method.toUpperCase()
  const form = requestBody?.kind === 'form' ? requestBody.fields.filter((f) => f.fileName === undefined) : null
  if (verb === 'HEAD') parts.push('--head')
  else if (verb !== 'GET' || requestBody) parts.push(`--request ${quote(method)}`)
  parts.push(`--url ${quote(url)}`)
  for (const [name, value] of requestHeaders) {
    if (name.startsWith('@')) continue
    // O curl precisa definir o boundary do próprio multipart.
    if (form && name.toLowerCase() === 'content-type' && value.toLowerCase().startsWith('multipart/')) continue
    // `Nome;` é como o curl envia um header vazio.
    parts.push(`--header ${quote(value === '' ? `${name};` : `${name}: ${value}`)}`)
  }
  if (form) {
    for (const field of form) parts.push(`--form-string ${quote(`${field.name}=${field.value ?? ''}`)}`)
  } else if (requestBody?.kind === 'text') {
    parts.push(`--data-raw ${quote(requestBody.text)}`)
  }
  return parts.join(' \\\n  ')
}
