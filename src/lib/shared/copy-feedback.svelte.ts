import { copyText } from './clipboard'

const FEEDBACK_MS = 1800

/** Copia e troca o rótulo do botão por "Copiado" por um instante. */
export class CopyFeedback {
  private done = $state<{ key: string; ok: boolean } | null>(null)
  private timer: ReturnType<typeof setTimeout> | undefined

  async run(text: string, key: string) {
    const ok = await copyText(text)
    this.done = { key, ok }
    clearTimeout(this.timer)
    this.timer = setTimeout(() => (this.done = null), FEEDBACK_MS)
  }

  label(key: string, idle: string): string {
    if (this.done?.key !== key) return idle
    return this.done.ok ? 'Copiado' : 'Falha ao copiar'
  }
}
