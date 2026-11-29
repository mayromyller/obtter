import { copyText } from '../shared/clipboard'
import { bodyText } from './body'
import { buildCurl, curlOmissions } from './curl'
import type { Body, NetworkDetail } from './types'

const FEEDBACK_MS = 1500

export function canCopy(body: Body | null | undefined): boolean {
  return !!body && bodyText(body) !== null
}

/** Copia cURL e corpos, com o aviso curto que aparece ao lado do botão. */
class Copier {
  feedback = $state<string | null>(null)
  private timer: ReturnType<typeof setTimeout> | undefined

  private async copy(text: string, done: string) {
    const ok = await copyText(text)
    this.feedback = ok ? done : 'Falha ao copiar'
    clearTimeout(this.timer)
    this.timer = setTimeout(() => (this.feedback = null), FEEDBACK_MS)
  }

  curl(detail: NetworkDetail) {
    const omitted = curlOmissions(detail.requestBody)
    this.copy(buildCurl(detail), omitted ? `cURL copiado sem ${omitted}` : 'cURL copiado')
  }

  body(body: Body | null | undefined, what: string) {
    const text = body ? bodyText(body) : null
    if (text !== null) this.copy(text, `${what} copiado`)
  }
}

export const copier = new Copier()
