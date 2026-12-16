<!-- Estado vazio ou aviso dentro de um painel: ícone, título, uma frase e, se houver, uma ação. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from './Icon.svelte'

  let { icon = 'info', title, text = '', children }: { icon?: IconName; title: string; text?: string; children?: Snippet } = $props()
</script>

<div class="note">
  <Icon name={icon} size={20} />
  <strong>{title}</strong>
  {#if text}<span>{text}</span>{/if}
  {#if children}<div class="action">{@render children()}</div>{/if}
</div>

<style>
  .note { display: flex; flex-direction: column; align-items: center; gap: 3px; padding: 16px; text-align: center; color: var(--muted); border-block: 1px solid var(--line); }
  strong { color: var(--text); font-weight: 600; }
  span { max-width: 420px; font-size: 12px; }
  .action { margin-top: 8px; color: var(--text); }
</style>
