<!-- "Copiar como": cURL e os corpos que existem. Os atalhos u e c fazem o mesmo na aba Network. -->
<script lang="ts">
  import Icon from '../shared/Icon.svelte'
  import { hideUntilPlaced, place } from '../shared/popover'
  import { canCopy, copier } from './copy.svelte'
  import type { NetworkDetail } from './types'

  let { id, detail, label }: { id: string; detail: NetworkDetail | null; label: string } = $props()
  let anchor: HTMLButtonElement | undefined = $state()
  let menu: HTMLDivElement | undefined = $state()

  function run(action: (detail: NetworkDetail) => void) {
    if (detail) action(detail)
    menu?.hidePopover()
  }
</script>

{#if copier.feedback}<span class="feedback" role="status">{copier.feedback}</span>{/if}
<button bind:this={anchor} class="btn" popovertarget={id} disabled={!detail} aria-label="Copiar como" title="Copiar como">
  <Icon name="copy" /><span class="label">{label}</span>
</button>
<div
  bind:this={menu}
  {id}
  class="pop menu"
  popover
  onbeforetoggle={hideUntilPlaced}
  ontoggle={(event) => place(event, anchor, 'below-end')}
>
  <button onclick={() => run((d) => copier.curl(d))}>cURL <kbd>u</kbd></button>
  <button disabled={!canCopy(detail?.responseBody)} onclick={() => run((d) => copier.body(d.responseBody, 'Corpo da resposta'))}>
    Corpo da resposta <kbd>c</kbd>
  </button>
  <button disabled={!canCopy(detail?.requestBody)} onclick={() => run((d) => copier.body(d.requestBody, 'Corpo da requisição'))}>
    Corpo da requisição
  </button>
</div>

<style>
  .feedback { font-size: 12px; color: var(--muted); white-space: nowrap; }
</style>
