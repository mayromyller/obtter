<!-- Estado de uma métrica: sempre ícone e texto, nunca só a cor. -->
<script lang="ts">
  import type { Level } from './metrics'

  let { level }: { level: Level } = $props()
  const LEVELS: Record<Level, string> = { ok: 'Bom', warn: 'Atenção', critical: 'Crítico' }
</script>

<span class="level {level}">
  <svg viewBox="0 0 16 16" aria-hidden="true">
    {#if level === 'ok'}
      <path d="M3.5 8.5l3 3 6-7" />
    {:else if level === 'warn'}
      <path d="M8 2.5 14.5 13.5h-13z M8 6.5v3 M8 11.5v.1" />
    {:else}
      <path d="M8 1.5a6.5 6.5 0 1 0 0 13a6.5 6.5 0 1 0 0-13z M5.5 5.5l5 5 M10.5 5.5l-5 5" />
    {/if}
  </svg>
  {LEVELS[level]}
</span>

<style>
  .level { display: inline-flex; flex: none; align-items: center; gap: 4px; font-size: 11px; font-weight: 600; white-space: nowrap; }
  svg { width: 14px; height: 14px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
  .ok { color: var(--ok); }
  .warn { color: var(--warn); }
  .critical { color: var(--bad); }
</style>
