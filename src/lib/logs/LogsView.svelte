<!-- Aba Native Logs: o logcat do app, com busca, níveis e o detalhe ao lado. -->
<script lang="ts">
  import { CopyFeedback } from '../shared/copy-feedback.svelte'
  import { deviceLabel, deviceName } from '../shared/device'
  import Icon from '../shared/Icon.svelte'
  import Note from '../shared/Note.svelte'
  import { session } from '../shared/session.svelte'
  import VirtualList from '../shared/VirtualList.svelte'
  import { countAfter, findBySeq, LEVEL_FILTERS, viewLogs } from './filters'
  import { agentText, extraLines, firstLine, formatTime, LEVEL_LABEL, levelTone, moreLabel } from './format'
  import LogDetail from './LogDetail.svelte'
  import { emptyNotice, liveStatus, scopeDevices } from './status'
  import { logs } from './store.svelte'
  import type { LogEntry } from './types'

  const CONFIRM_MS = 3000

  const copy = new CopyFeedback()
  let confirmingClear = $state(false)
  let confirmTimer: ReturnType<typeof setTimeout>
  let search: HTMLInputElement
  let list: ReturnType<typeof VirtualList<LogEntry>> | undefined = $state()
  let following = $state(true)
  /** Última entrada vista no fim da lista, para contar as novas quando a rolagem sai dele. */
  let seenSeq = $state(0)

  const scope = $derived(scopeDevices(session.devices, session.selectedDeviceId))
  const view = $derived(
    viewLogs(logs.rows, {
      deviceId: session.selectedDeviceId,
      query: logs.query,
      showConsole: logs.showConsole,
      level: logs.level,
    }),
  )
  const notice = $derived(emptyNotice(scope, view))
  const live = $derived(liveStatus(scope))
  const dropped = $derived(scope.reduce((total, d) => total + d.logsDropped, 0))
  const names = $derived(new Map(session.devices.map((d) => [d.id, deviceName(d)])))
  // A coluna do dispositivo só aparece em "Todos" com logs de mais de um.
  const showDevice = $derived(!session.selectedDeviceId && view.all.some((e) => e.deviceId !== view.all[0]!.deviceId))
  const selected = $derived(logs.selectedSeq === null ? null : findBySeq(logs.rows, logs.selectedSeq))
  const newer = $derived(following ? 0 : countAfter(view.shown, seenSeq))

  $effect(() => {
    if (following) seenSeq = view.shown.at(-1)?.seq ?? 0
  })

  function select(seq: number) {
    logs.selectedSeq = seq
    logs.open = true
  }

  function move(step: number) {
    const rows = view.shown
    if (!rows.length) return
    const current = rows.findIndex((r) => r.seq === logs.selectedSeq)
    const index = current < 0 ? (step > 0 ? 0 : rows.length - 1) : Math.min(rows.length - 1, Math.max(0, current + step))
    logs.selectedSeq = rows[index]!.seq
    list?.scrollToIndex(index)
  }

  function resetFilters() {
    logs.query = ''
    logs.level = 'all'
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
    logs.open = false
    logs.clear(session.selectedDeviceId)
  }

  function copyForAgent() {
    const apps = [...new Set(scope.map((d) => d.appName).filter(Boolean))]
    copy.run(
      agentText({
        app: apps.join(', ') || 'app sem nome',
        devices: scope.length === 1 ? deviceLabel(scope[0]!) : `${scope.length} dispositivos`,
        port: session.server?.port ?? null,
        all: view.all,
        shown: view.shown,
        filtered: logs.level !== 'all' || !!logs.query.trim() || (!logs.showConsole && view.consoleCount > 0),
        selected: logs.open ? selected : null,
        dropped,
      }),
      'agent',
    )
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey) return
    const target = event.target as HTMLElement
    if (target === search) {
      if (event.key === 'Escape') {
        logs.query = ''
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
      Enter: () => logs.selectedSeq !== null && (logs.open = true),
      Escape: () => {
        confirmingClear = false
        logs.open = false
      },
      '/': () => search.focus(),
      c: () => logs.open && selected && copy.run(selected.message, 'message'),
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
  <header class="head">
    <h1>Native Logs</h1>
    <span class="live {live.tone}" title={live.title || undefined}><span class="dot" aria-hidden="true"></span>{live.label}</span>
    <span class="spacer"></span>
    <label class="search">
      <Icon name="search" />
      <input bind:this={search} bind:value={logs.query} type="search" placeholder="Filtrar tag ou mensagem" aria-label="Filtrar logs" />
      <kbd>/</kbd>
    </label>
    <!-- TODO(design): botão Pausar/Retomar aqui. O app ainda não pausa a captura (item "Pause and resume capture" do roadmap). -->
    <button class="btn" class:danger={confirmingClear} onclick={clear} disabled={!view.all.length} title="Atalho: x, x">
      <Icon name="trash" />{confirmingClear ? 'Confirmar limpeza' : 'Limpar'}
    </button>
  </header>

  <div class="list">
    {#if view.all.length}
      <div class="bar">
        <div class="chips" role="group" aria-label="Nível">
          {#each LEVEL_FILTERS as [id, label] (id)}
            <button class="chip" aria-pressed={logs.level === id} onclick={() => (logs.level = id)}>{label} <small>{view.counts[id]}</small></button>
          {/each}
        </div>
        <span class="sep" aria-hidden="true"></span>
        <button
          class="chip"
          aria-pressed={logs.showConsole}
          onclick={() => logs.setShowConsole(!logs.showConsole)}
          title="Linhas da tag ReactNativeJS: o console.log do JS repetido no logcat. Ocultas por padrão."
        >
          <Icon name="terminal" size={14} />console.log <small>{view.consoleCount}</small>
        </button>
        <span class="spacer"></span>
        {#if dropped}
          <span class="dropped" title="O buffer do app encheu numa rajada; as linhas mais antigas saíram antes de serem enviadas.">{dropped} linhas descartadas pelo app</span>
        {/if}
        <span class="count">{view.shown.length} de {view.all.length}</span>
        <button class="btn small" onclick={copyForAgent} title="Copia os logs em texto organizado para um agent">
          <Icon name="sparkle" />{copy.label('agent', 'Copiar')}
        </button>
      </div>
    {/if}

    {#if notice}
      <Note icon={notice.icon} title={notice.title} text={notice.text}>
        {#if notice.action === 'console'}
          <button class="btn" onclick={() => logs.setShowConsole(true)}>Mostrar console.log</button>
        {:else if notice.action === 'filters'}
          <button class="btn" onclick={resetFilters}>Limpar filtros</button>
        {/if}
      </Note>
    {:else}
      <div class="rows">
        <VirtualList bind:this={list} bind:following items={view.shown} rowHeight={26}>
          {#snippet row(entry: LogEntry)}
            {@const first = firstLine(entry.message)}
            {@const extra = extraLines(entry.message)}
            <button class="row" aria-pressed={entry.seq === logs.selectedSeq} onclick={() => select(entry.seq)} title="{entry.tag}: {first.slice(0, 300)}">
              <span class="time">{formatTime(entry.time)}</span>
              {#if showDevice}<span class="device">{names.get(entry.deviceId) ?? entry.deviceId}</span>{/if}
              <span class="level {levelTone(entry.level)}">{LEVEL_LABEL[entry.level]}</span>
              <span class="tag">{entry.tag}</span>
              {#if entry.previousRun}<span class="previous"><Icon name="history" size={13} />execução anterior</span>{/if}
              <span class="message">{first}</span>
              {#if extra}<span class="more">{moreLabel(extra)}</span>{/if}
            </button>
          {/snippet}
        </VirtualList>
        {#if newer}
          <button class="newer" onclick={() => list?.scrollToEnd()} title="Volta a seguir o fim da lista">
            <Icon name="down" size={14} />{newer} {newer === 1 ? 'nova' : 'novas'}
          </button>
        {/if}
      </div>
    {/if}
  </div>

  <div class="detail">
    {#if logs.open && selected}
      <LogDetail entry={selected} device={session.devices.find((d) => d.id === selected.deviceId) ?? null} {copy} />
    {:else}
      <Note title="Nenhum log aberto" text="Clique numa linha, ou use ↑ ↓ e Enter." />
    {/if}
  </div>
</div>

<style>
  .view { flex: 1; display: grid; min-width: 0; min-height: 0; grid-template: 'head head' auto 'list detail' minmax(0, 1fr) / minmax(0, 1.4fr) minmax(320px, 1fr); }
  @media (max-width: 900px) { .view { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); } }

  .head { grid-area: head; display: flex; flex-wrap: wrap; align-items: center; gap: 8px; min-width: 0; padding: 8px; border-bottom: 1px solid var(--line); }
  h1 { margin: 0 8px 0 4px; font-size: 15px; font-weight: 600; }
  .live { display: flex; align-items: center; gap: 6px; font-size: 12px; color: var(--muted); }
  .dot { width: 7px; height: 7px; border-radius: 50%; background: var(--muted); }
  .live.ok .dot { background: var(--ok); }
  .live.warn .dot { background: var(--warn); }
  .search { flex: 0 1 320px; min-width: 160px; display: flex; align-items: center; gap: 10px; height: 32px; padding: 0 10px; color: var(--muted); background: var(--bg); border: 1px solid var(--muted); border-radius: var(--radius); }
  .search:focus-within { border-color: var(--accent); }
  .search input { flex: 1; align-self: stretch; min-width: 0; color: var(--text); background: none; border: 0; outline: 0; }
  .head :global(.btn) { height: 32px; gap: 10px; }

  .list { grid-area: list; display: flex; flex-direction: column; min-width: 0; min-height: 0; border-right: 1px solid var(--line); }
  .list > :global(.note) { margin: 12px; }
  .bar { display: flex; flex: none; flex-wrap: wrap; align-items: center; gap: 8px; padding: 6px; border-bottom: 1px solid var(--line); }
  .chips { display: flex; gap: 2px; }
  .chip { display: flex; align-items: center; gap: 6px; height: 28px; padding: 0 8px; white-space: nowrap; background: none; border: 0; border-radius: var(--radius); }
  .chip[aria-pressed='true'] { background: var(--select); }
  @media (hover: hover) { .chip:not([aria-pressed='true']):hover { background: var(--raised); } }
  .sep { width: 1px; height: 18px; background: var(--line); }
  .dropped { font-size: 12px; color: var(--warn); white-space: nowrap; }
  .count { font-size: 12px; color: var(--muted); white-space: nowrap; font-variant-numeric: tabular-nums; }
  .bar :global(.btn.small) { height: 28px; gap: 8px; padding: 0 10px; }

  .rows { position: relative; flex: 1; display: flex; flex-direction: column; min-height: 0; padding-top: 6px; font: 11.5px var(--mono); }
  .row { display: flex; align-items: center; gap: 10px; width: calc(100% - 12px); height: 100%; margin: 0 6px; padding: 0 8px; text-align: left; white-space: nowrap; font: inherit; background: none; border: 0; border-radius: var(--radius); }
  @media (hover: hover) { .row:hover { background: var(--raised); } }
  .row[aria-pressed='true'] { background: var(--select); }
  .time { flex: none; color: var(--muted); font-variant-numeric: tabular-nums; }
  .device { flex: none; width: 76px; overflow: hidden; text-overflow: ellipsis; color: var(--muted); }
  .level { flex: none; width: 54px; font-weight: 600; color: var(--muted); }
  .level.bad { color: var(--bad); }
  .level.warn { color: var(--warn); }
  .tag { flex: none; width: 120px; overflow: hidden; text-overflow: ellipsis; color: var(--muted); }
  .message { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .previous, .more { flex: none; display: flex; align-items: center; gap: 4px; padding: 0 6px; font: 11px/18px var(--ui); border-radius: 4px; }
  .previous { color: var(--warn); border: 1px solid currentColor; }
  .more { color: var(--muted); background: var(--raised); }
  .newer { position: absolute; bottom: 8px; left: 50%; transform: translateX(-50%); display: flex; align-items: center; gap: 6px; height: 28px; padding: 0 12px; font: 600 12px var(--ui); color: var(--on-accent); background: var(--accent); border: 0; border-radius: 14px; box-shadow: 0 4px 14px var(--shadow); }

  .detail { grid-area: detail; display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .detail > :global(.note) { margin: 12px; }
</style>
