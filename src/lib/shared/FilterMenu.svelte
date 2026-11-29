<!-- Filtro de múltipla escolha num menu: o botão mostra o que está marcado. Substitui o ChipGroup. -->
<script lang="ts">
  import { hideUntilPlaced, place } from './popover'

  let { id, label, options, selected = $bindable() }: {
    id: string
    label: string
    options: readonly string[]
    selected: string[]
  } = $props()

  let anchor: HTMLButtonElement | undefined = $state()

  const summary = $derived(
    !selected.length ? label : selected.length <= 2 ? `${label}: ${selected.join(', ')}` : `${label} · ${selected.length}`,
  )

  function toggle(option: string) {
    selected = selected.includes(option) ? selected.filter((o) => o !== option) : [...selected, option]
  }
</script>

<button bind:this={anchor} class="trigger" class:active={selected.length > 0} popovertarget={id} aria-label="Filtrar por {label.toLowerCase()}: {selected.length ? selected.join(', ') : 'todos'}">
  {summary}
  <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m7 10 5 5 5-5" /></svg>
</button>
<div {id} class="pop menu" popover onbeforetoggle={hideUntilPlaced} ontoggle={(event) => place(event, anchor, 'below-end')}>
  <div class="options" role="group" aria-label={label}>
    {#each options as option (option)}
      <label class="option">
        <input type="checkbox" checked={selected.includes(option)} onchange={() => toggle(option)} />
        {option}
      </label>
    {/each}
  </div>
  <button class="reset" disabled={!selected.length} onclick={() => (selected = [])}>Mostrar todos</button>
</div>

<style>
  .trigger { display: inline-flex; flex: none; align-items: center; gap: 4px; height: 32px; padding: 0 8px 0 10px; font-size: 12px; white-space: nowrap; background: none; border: 1px solid var(--line); border-radius: var(--radius); }
  .trigger.active { background: var(--select); border-color: var(--select); font-weight: 600; }
  @media (hover: hover) { .trigger:not(.active):hover { background: var(--raised); } }
  .trigger svg { width: 14px; height: 14px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; color: var(--muted); }
  .menu { width: 200px; }
  .options { display: flex; flex-direction: column; }
  .option { display: flex; align-items: center; gap: 8px; padding: 5px 9px; border-radius: var(--radius); cursor: pointer; }
  @media (hover: hover) { .option:hover { background: var(--raised); } }
  .option input { accent-color: var(--accent); margin: 0; }
  .reset { margin-top: 4px; border-top: 1px solid var(--line) !important; border-radius: 0 0 var(--radius) var(--radius) !important; color: var(--muted); }
</style>
