<script lang="ts">
  import { onMount } from 'svelte'
  import Connection from './lib/shared/Connection.svelte'
  import Icon, { type IconName } from './lib/shared/Icon.svelte'
  import { readPref, writePref } from './lib/shared/prefs'
  import { session } from './lib/shared/session.svelte'
  import LogsView from './lib/logs/LogsView.svelte'
  import NetworkView from './lib/network/NetworkView.svelte'
  import OverviewView from './lib/overview/OverviewView.svelte'
  import PerformanceView from './lib/performance/PerformanceView.svelte'

  const tabs: { id: string; label: string; icon: IconName }[] = [
    { id: 'overview', label: 'Overview', icon: 'grid' },
    { id: 'network', label: 'Network', icon: 'net' },
    { id: 'performance', label: 'Performance', icon: 'perf' },
    { id: 'logs', label: 'Native Logs', icon: 'logs' },
  ]
  let activeId = $state(tabs[0].id)

  /** A lateral começa comprimida, só com ícones. */
  let wide = $state(readPref('obtter.side') === 'wide')

  /** `null` segue o sistema; o botão inverte o tema que está na tela. */
  let theme = $state(readPref('obtter.theme'))

  $effect(() => {
    if (theme === 'light' || theme === 'dark') document.documentElement.dataset.theme = theme
    else delete document.documentElement.dataset.theme
  })

  function toggleTheme() {
    const dark = theme ? theme === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches
    theme = dark ? 'light' : 'dark'
    writePref('obtter.theme', theme)
  }

  function toggleSide() {
    wide = !wide
    writePref('obtter.side', wide ? 'wide' : 'icons')
  }

  onMount(() => void session.start())
</script>

<div class="app">
  <aside class="side" class:wide>
    <button class="item" onclick={toggleSide} aria-expanded={wide} aria-label={wide ? 'Comprimir menu' : 'Expandir menu'} title={wide ? 'Comprimir menu' : 'Expandir menu'}>
      <Icon name="panel" size={20} />
      {#if wide}<span class="brand">obtter</span>{/if}
    </button>
    <!-- TODO(design): botão Gravando/Pausado, só na Overview, logo abaixo daqui. O app ainda não pausa a captura. -->
    <nav aria-label="Ferramentas">
      {#each tabs as tab (tab.id)}
        <button
          class="item"
          aria-current={tab.id === activeId ? 'page' : undefined}
          aria-label={tab.label}
          title={tab.label}
          onclick={() => (activeId = tab.id)}
        >
          <Icon name={tab.icon} size={20} />
          {#if wide}<span>{tab.label}</span>{/if}
        </button>
      {/each}
    </nav>
    <span class="spacer"></span>
    <button class="item" onclick={toggleTheme} aria-label="Alternar tema" title="Alternar tema">
      <Icon name="theme" size={20} />
      {#if wide}<span>Alternar tema</span>{/if}
    </button>
    <Connection {wide} />
  </aside>

  <main>
    {#if activeId === 'overview'}
      <OverviewView onOpen={(id) => (activeId = id)} />
    {:else if activeId === 'network'}
      <NetworkView />
    {:else if activeId === 'logs'}
      <LogsView />
    {:else}
      <PerformanceView />
    {/if}
  </main>
</div>

<style>
  /* Sem barra de cima: a marca fica no botão da lateral e o tema, no pé dela. */
  .app { display: grid; height: 100%; grid-template: 'side main' minmax(0, 1fr) / auto minmax(0, 1fr); }
  .brand { font-size: 15px; font-weight: 600; color: var(--text); }

  .side { grid-area: side; display: flex; flex-direction: column; align-items: center; gap: 4px; width: 56px; padding: 10px 0; overflow: auto; border-right: 1px solid var(--line); }
  .side.wide { width: 208px; align-items: stretch; padding: 10px 8px; }
  nav { display: flex; flex-direction: column; gap: 4px; margin-top: 8px; }
  .item { display: flex; flex: none; align-items: center; justify-content: center; gap: 10px; width: 40px; height: 40px; padding: 0; color: var(--muted); white-space: nowrap; background: none; border: 0; border-radius: 8px; }
  .wide .item { width: 100%; justify-content: flex-start; padding: 0 10px; }
  .item[aria-current='page'] { background: var(--raised); color: var(--text); font-weight: 600; }
  @media (hover: hover) { .item:hover { background: var(--raised); color: var(--text); } }

  main { grid-area: main; display: flex; min-width: 0; min-height: 0; background: var(--panel); }
</style>
