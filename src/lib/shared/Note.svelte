<!-- Estado vazio ou aviso dentro de um painel: ícone, título e uma frase. -->
<script lang="ts">
  import Icon, { type IconName } from './Icon.svelte'

  let { icon = 'info', title, text = '' }: { icon?: IconName; title: string; text?: string } = $props()
</script>

<div class="note">
  <Icon name={icon} size={20} />
  <strong>{title}</strong>
  {#if text}<span>{text}</span>{/if}
</div>

<style>
  .note { display: flex; flex-direction: column; align-items: center; gap: 3px; padding: 16px; text-align: center; color: var(--muted); border-block: 1px solid var(--line); }
  strong { color: var(--text); font-weight: 600; }
  span { font-size: 12px; }
</style>
