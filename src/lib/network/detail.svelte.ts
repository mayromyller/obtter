import { untrack } from 'svelte'
import { network } from './store.svelte'
import type { NetworkDetail, NetworkSummary } from './types'

/**
 * Carrega o detalhe da requisição que `row` devolve. Chame na inicialização do componente.
 * O objeto do resumo só muda quando a requisição muda, e aí o detalhe é recarregado.
 */
export function useDetail(row: () => NetworkSummary | null) {
  let detail = $state.raw<NetworkDetail | null>(null)

  $effect(() => {
    const current = row()
    if (!current) {
      detail = null
      return
    }
    // Mantém o detalhe atual na tela enquanto atualiza a mesma requisição.
    if (untrack(() => detail?.seq) !== current.seq) detail = null
    let stale = false
    network.detail(current.seq).then((value) => {
      if (!stale) detail = value
    })
    return () => (stale = true)
  })

  return {
    get current() {
      return detail
    },
  }
}
