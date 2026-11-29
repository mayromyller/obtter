<script lang="ts">
  import FilterMenu from '../shared/FilterMenu.svelte'
  import Icon from '../shared/Icon.svelte'
  import Note from '../shared/Note.svelte'
  import { session } from '../shared/session.svelte'
  import VirtualList from '../shared/VirtualList.svelte'
  import { copier } from './copy.svelte'
  import CopyMenu from './CopyMenu.svelte'
  import DetailPanel from './DetailPanel.svelte'
  import { useDetail } from './detail.svelte'
  import { formatDuration, splitUrl } from './display'
  import { filterRows, METHOD_OPTIONS, STATUS_OPTIONS } from './filters'
  import StatusLabel from './StatusLabel.svelte'
  import { network } from './store.svelte'
  import type { NetworkSummary } from './types'

  const CONFIRM_MS = 3000

  let confirmingClear = $state(false)
  let search: HTMLInputElement
  let list: ReturnType<typeof VirtualList<NetworkSummary>> | undefined = $state()
  let confirmTimer: ReturnType<typeof setTimeout>

  const rows = $derived(
    filterRows(network.rows, {
      deviceId: session.selectedDeviceId,
      query: network.query,
      methods: network.methods,
      statuses: network.statuses,
    }),
  )
  const dropped = $derived(
    session.devices
      .filter((d) => !session.selectedDeviceId || d.id === session.selectedDeviceId)
      .reduce((total, d) => total + d.dropped, 0),
  )
  /** O seletor fica no popover da lateral; aqui só aparece o filtro ativo. */
  const device = $derived(session.devices.find((d) => d.id === session.selectedDeviceId) ?? null)
  // O objeto do resumo só muda quando a requisição muda.
  const selected = $derived(network.rows.find((r) => r.seq === network.selectedSeq) ?? null)
  const detail = useDetail(() => (network.open ? selected : null))

  function select(seq: number) {
    network.selectedSeq = seq
    network.open = true
  }

  function move(step: number) {
    if (!rows.length) return
    const current = rows.findIndex((r) => r.seq === network.selectedSeq)
    const index = current < 0 ? (step > 0 ? 0 : rows.length - 1) : Math.min(rows.length - 1, Math.max(0, current + step))
    network.selectedSeq = rows[index].seq
    list?.scrollToIndex(index)
  }

  /** O primeiro acionamento pede confirmação; o segundo limpa. */
  function clear() {
    clearTimeout(confirmTimer)
    if (!confirmingClear) {
      confirmingClear = true
      confirmTimer = setTimeout(() => (confirmingClear = false), CONFIRM_MS)
      return
    }
    confirmingClear = false
    network.open = false
    network.clear(session.selectedDeviceId)
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey) return
    const target = event.target as HTMLElement
    if (target === search) {
      if (event.key === 'Escape') {
        network.query = ''
        search.blur()
      } else if (event.key === 'Enter') search.blur()
      return
    }
    if (target.closest('select, [popover]')) return
    // Esc com um menu aberto só fecha o menu.
    if (event.key === 'Escape' && document.querySelector(':popover-open')) return
    // Enter e espaço em botões continuam acionando o próprio botão.
    if (event.key === 'Enter' && target.closest('button, input') && !target.closest('.row')) return

    const actions: Record<string, () => void> = {
      ArrowUp: () => move(-1),
      ArrowDown: () => move(1),
      Enter: () => network.selectedSeq !== null && (network.open = true),
      Escape: () => {
        confirmingClear = false
        network.open = false
      },
      '/': () => search.focus(),
      c: () => network.open && copier.body(detail.current?.responseBody, 'Corpo da resposta'),
      u: () => network.open && detail.current && copier.curl(detail.current),
      x: clear,
    }
    const action = actions[event.key]
    if (!action || (event.key === 'x' && event.repeat)) return
    event.preventDefault()
    action()
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="view">
  <header class="head" aria-label="Requisição selecionada e filtros">
    <div class="req">
      <div class="url" title={selected?.url.slice(0, 500)}>
        {#if selected}
          <b class="method">{selected.method}</b><code>{selected.url}</code>
        {:else}
          <span class="muted">Nenhuma requisição selecionada</span>
        {/if}
      </div>
      <CopyMenu id="copy-network" detail={network.open ? detail.current : null} label="Copiar" />
      <!-- TODO(design): botão primário Reenviar aqui. O app ainda não reenvia requisições. -->
    </div>
    <div class="toolbar">
      <label class="search">
        <Icon name="search" />
        <input bind:this={search} bind:value={network.query} type="search" placeholder="Filtrar pela URL" aria-label="Buscar na URL" />
        <kbd>/</kbd>
      </label>
      <FilterMenu id="filter-method" label="Método" options={METHOD_OPTIONS} bind:selected={network.methods} />
      <FilterMenu id="filter-status" label="Status" options={STATUS_OPTIONS} bind:selected={network.statuses} />
      {#if device}
        <button class="device" popovertarget="connection" title="Trocar o dispositivo">Dispositivo: {device.name ?? device.id}</button>
      {/if}
      {#if dropped}
        <span class="dropped" title="O app ficou desconectado e a fila do SDK encheu.">{dropped} eventos descartados pelo app</span>
      {/if}
      <span class="count">{rows.length} de {network.rows.length}</span>
      <button class="btn" class:danger={confirmingClear} onclick={clear} disabled={!network.rows.length} title="Atalho: x">
        <Icon name="trash" />{confirmingClear ? 'Confirmar limpeza' : 'Limpar'}
      </button>
    </div>
  </header>

  <div class="list">
    {#if rows.length}
      <VirtualList bind:this={list} items={rows} rowHeight={46}>
        {#snippet row(item: NetworkSummary)}
          {@const parts = splitUrl(item.url)}
          <button class="row" aria-pressed={item.seq === network.selectedSeq} onclick={() => select(item.seq)} title={item.url.slice(0, 500)}>
            <StatusLabel row={item} />
            <span class="what">
              <span class="line">
                <b class="method">{item.method}</b>
                <span class="path"><span class="dim">{parts.dir}</span>{parts.name}<span class="dim">{parts.query}</span></span>
              </span>
              <small class="host">{parts.host}</small>
            </span>
            <span class="nums">
              <span>{item.state === 'pending' ? '···' : formatDuration(item.duration)}</span>
              <small>{new Date(item.startedAt).toLocaleTimeString()}</small>
            </span>
          </button>
        {/snippet}
      </VirtualList>
    {:else if network.rows.length}
      <Note icon="search" title="Nenhuma requisição corresponde aos filtros" />
    {:else}
      <Note title="Aguardando requisições" text="No app, chame Obtter.connect() no início do arquivo de entrada." />
    {/if}
  </div>

  <div class="detail">
    {#if network.open && detail.current}
      <DetailPanel detail={detail.current} />
    {:else}
      <Note title="Nenhuma requisição aberta" text="Clique numa linha, ou use ↑ ↓ e Enter." />
    {/if}
  </div>
</div>

<style>
  .view { flex: 1; display: grid; min-width: 0; min-height: 0; grid-template: 'head head' auto 'list detail' minmax(0, 1fr) / minmax(300px, 1fr) minmax(360px, 1.05fr); }
  @media (max-width: 900px) { .view { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); } }
  .method { flex: none; font: 600 11px var(--mono); color: var(--muted); }

  .head { grid-area: head; display: flex; flex-direction: column; gap: 8px; min-width: 0; padding: 8px; border-bottom: 1px solid var(--line); }
  .req { display: flex; align-items: center; gap: 8px; }
  .url { flex: 1; display: flex; align-items: center; gap: 8px; min-width: 0; height: 32px; padding: 0 12px; background: var(--bg); border: 1px solid var(--line); border-radius: var(--radius); }
  .url code { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12px; user-select: all; }
  .req :global(.btn) { height: 32px; gap: 10px; }
  .toolbar { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 12px; }
  .toolbar :global(.btn) { height: 32px; gap: 10px; }
  .search { flex: 1 1 220px; display: flex; align-items: center; gap: 10px; height: 32px; padding: 0 10px; color: var(--muted); background: var(--bg); border: 1px solid var(--muted); border-radius: var(--radius); }
  .search:focus-within { border-color: var(--accent); }
  .search input { flex: 1; align-self: stretch; min-width: 0; color: var(--text); background: none; border: 0; outline: 0; }
  /* Mesmo visual de um FilterMenu com filtro marcado. */
  .device { flex: none; max-width: 220px; height: 32px; padding: 0 10px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12px; font-weight: 600; background: var(--select); border: 1px solid var(--select); border-radius: var(--radius); }
  .dropped { font-size: 12px; color: var(--warn); }
  .count { font-size: 12px; color: var(--muted); white-space: nowrap; font-variant-numeric: tabular-nums; }

  .list { grid-area: list; display: flex; flex-direction: column; min-width: 0; min-height: 0; padding-top: 6px; border-right: 1px solid var(--line); }
  .row { display: grid; grid-template-columns: 60px minmax(0, 1fr) auto; gap: 10px; align-items: center; width: calc(100% - 12px); height: calc(100% - 2px); margin: 1px 6px; padding: 0 8px; text-align: left; background: none; border: 0; border-radius: var(--radius); }
  @media (hover: hover) { .row:hover { background: var(--raised); } }
  .row[aria-pressed='true'] { background: var(--select); }
  .what { display: flex; flex-direction: column; min-width: 0; }
  .line { display: flex; align-items: center; gap: 7px; min-width: 0; }
  .path { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font: 500 12px var(--mono); }
  .dim { color: var(--muted); font-weight: 400; }
  .host { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .nums { display: flex; flex-direction: column; align-items: flex-end; font: 11.5px var(--mono); white-space: nowrap; font-variant-numeric: tabular-nums; }

  .detail { grid-area: detail; display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .list > :global(.note), .detail > :global(.note) { margin: 12px; }
</style>
