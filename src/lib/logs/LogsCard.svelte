<!-- Cartão da Overview: as últimas entradas. Uma entrada com várias linhas abre a pilha logo abaixo. -->
<script lang="ts">
  import { tick } from 'svelte'
  import { SvelteSet } from 'svelte/reactivity'
  import { deviceName } from '../shared/device'
  import { session } from '../shared/session.svelte'
  import { viewLogs } from './filters'
  import { extraLines, firstLine, formatTime, LEVEL_LABEL, levelTone, moreLabel } from './format'
  import { emptyNotice, scopeDevices } from './status'
  import { logs } from './store.svelte'
  import type { LogEntry } from './types'

  let { onOpen }: { onOpen: () => void } = $props()

  const LIMIT = 100

  const scope = $derived(scopeDevices(session.devices, session.selectedDeviceId))
  const view = $derived(
    viewLogs(logs.rows, { deviceId: session.selectedDeviceId, query: '', showConsole: logs.showConsole, level: 'all' }),
  )
  const recent = $derived(view.shown.slice(-LIMIT))
  const notice = $derived(emptyNotice(scope, view))
  const errors = $derived(view.shown.reduce((total, e) => total + (e.level === 'error' || e.level === 'fatal' ? 1 : 0), 0))
  const who = $derived.by(() => {
    if (scope.length === 1) return deviceName(scope[0]!)
    const ids = new Set(view.shown.map((e) => e.deviceId))
    const only = ids.size === 1 ? session.devices.find((d) => ids.has(d.id)) : undefined
    return only ? deviceName(only) : `${ids.size} dispositivos`
  })
  const expanded = new SvelteSet<number>()

  let box: HTMLDivElement | undefined = $state()
  let atEnd = true

  function onScroll() {
    if (box) atEnd = box.scrollHeight - box.scrollTop - box.clientHeight < 8
  }

  $effect(() => {
    recent
    if (atEnd) tick().then(() => box && (box.scrollTop = box.scrollHeight))
  })

  function toggle(seq: number) {
    if (expanded.has(seq)) expanded.delete(seq)
    else expanded.add(seq)
  }

  const restOf = (message: string) => message.slice(message.indexOf('\n') + 1)
</script>

{#snippet cells(entry: LogEntry)}
  <span class="time">{formatTime(entry.time)}</span>
  <span class="level {levelTone(entry.level)}">{LEVEL_LABEL[entry.level]}</span>
  <span class="tag">{entry.tag}</span>
  <span class="message">{firstLine(entry.message)}</span>
{/snippet}

<section class="card" aria-label="Native Logs">
  <h2>
    <span>Native Logs {#if view.shown.length}<small>{who} · {errors} {errors === 1 ? 'erro' : 'erros'}</small>{/if}</span>
    <button class="link" onclick={onOpen}>Abrir</button>
  </h2>
  {#if recent.length}
    <div class="lines" bind:this={box} onscroll={onScroll}>
      {#each recent as entry (entry.seq)}
        {@const extra = extraLines(entry.message)}
        {#if extra}
          <button class="line" aria-expanded={expanded.has(entry.seq)} onclick={() => toggle(entry.seq)} title="Mostrar ou esconder a pilha">
            {@render cells(entry)}
            <span class="more">{moreLabel(extra)}</span>
          </button>
          {#if expanded.has(entry.seq)}<pre class="stack">{restOf(entry.message)}</pre>{/if}
        {:else}
          <div class="line">{@render cells(entry)}</div>
        {/if}
      {/each}
    </div>
  {:else if notice}
    <p class="muted empty">{notice.title}. {notice.text}</p>
  {/if}
</section>

<style>
  .card { flex: 1; display: flex; flex-direction: column; min-height: 0; padding: 8px 12px; border-top: 1px solid var(--line); }
  h2 { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; margin-bottom: 4px; font-size: 12px; font-weight: 600; }
  h2 small { margin-left: 6px; font-weight: 400; }
  .link { padding: 0; font-size: 12px; color: var(--accent); background: none; border: 0; }
  @media (hover: hover) { .link:hover { text-decoration: underline; } }
  .empty { padding: 8px 0; font-size: 12px; }

  .lines { flex: 1; min-height: 0; overflow: auto; padding-top: 4px; font: 11px var(--mono); }
  .line { display: flex; align-items: center; gap: 8px; width: 100%; padding: 3px 8px; text-align: left; white-space: nowrap; font: inherit; background: none; border: 0; border-radius: var(--radius); }
  @media (hover: hover) { button.line:hover { background: var(--raised); } }
  .time { flex: none; color: var(--muted); font-variant-numeric: tabular-nums; }
  .level { flex: none; width: 7ch; font-weight: 600; color: var(--muted); }
  .level.bad { color: var(--bad); }
  .level.warn { color: var(--warn); }
  .tag { flex: none; width: 100px; overflow: hidden; text-overflow: ellipsis; color: var(--muted); }
  .message { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .more { flex: none; padding: 0 6px; font: 11px/17px var(--ui); color: var(--muted); background: var(--raised); border-radius: 4px; }
  .stack { max-height: 150px; margin: 2px 8px 6px; padding: 8px 10px; overflow: auto; line-height: 1.6; tab-size: 4; background: var(--bg); border: 1px solid var(--line); border-radius: var(--radius); }
</style>
