<!-- Estado do servidor e acesso pela rede. Era o ServerStatusBar do rodapé; agora abre pela lateral. -->
<script lang="ts">
  import { session } from './session.svelte'

  const server = $derived(session.server)
</script>

<div class="status">
  {#if session.error}
    <p class="bad" role="alert">{session.error}</p>
  {:else if !server}
    <p class="muted">Iniciando servidor…</p>
  {:else}
    {#if server.error}
      <p class="bad" role="alert">{server.error}</p>
    {:else}
      <p>Escutando na porta {server.port} · {server.lanAccess ? 'rede' : 'somente esta máquina'}</p>
    {/if}
    {#if server.warning}
      <p class="bad" role="alert">{server.warning}</p>
    {/if}
    <label title="Sem autenticação: qualquer aparelho da rede poderá enviar eventos.">
      <input type="checkbox" checked={server.lanAccess} onchange={(e) => session.setLanAccess(e.currentTarget.checked)} />
      Permitir conexões da rede
    </label>
    {#if server.lanAccess && server.addresses.length}
      <p class="muted">IP: {server.addresses.join(', ')}</p>
    {:else if !server.lanAccess}
      <p class="muted">Android por USB: <code>adb reverse tcp:{server.port} tcp:{server.port}</code></p>
    {/if}
  {/if}
</div>

<style>
  .status { display: flex; flex-direction: column; gap: 6px; font-size: 12px; }
  label { display: flex; align-items: center; gap: 6px; }
  input { accent-color: var(--accent); }
  code { font-size: 11px; overflow-wrap: anywhere; }
  .bad { color: var(--bad); }
</style>
