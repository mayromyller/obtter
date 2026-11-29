<!-- Rodapé da lateral: estado do SDK e do servidor. Abre a escolha de dispositivo e as opções de rede. -->
<script lang="ts">
  import DeviceSelector from './DeviceSelector.svelte'
  import { hideUntilPlaced, place } from './popover'
  import ServerStatus from './ServerStatus.svelte'
  import { session } from './session.svelte'

  let { wide }: { wide: boolean } = $props()
  let anchor: HTMLButtonElement | undefined = $state()

  const server = $derived(session.server)
  const connected = $derived(session.devices.filter((d) => d.connected))
  const selected = $derived(session.devices.find((d) => d.id === session.selectedDeviceId) ?? null)
  const problem = $derived(session.error ?? server?.error ?? server?.warning ?? null)

  const tone = $derived(problem ? 'bad' : connected.length ? 'ok' : 'wait')
  const title = $derived(
    problem
      ? 'Problema no servidor'
      : !server
        ? 'Iniciando servidor…'
        : selected
          ? `${selected.name ?? selected.id}${selected.connected ? '' : ' · desconectado'}`
          : connected.length === 0
            ? 'Aguardando o app'
            : connected.length === 1
              ? 'SDK conectado'
              : `${connected.length} apps conectados`,
  )
  const address = $derived(server ? `${server.lanAccess ? 'rede' : 'localhost'}:${server.port}` : '')
  const tooltip = $derived(problem ?? [title, address].filter(Boolean).join(', '))
</script>

<button
  bind:this={anchor}
  class="conn"
  class:wide
  popovertarget="connection"
  aria-label="{title}. Dispositivo e servidor"
  title={tooltip}
>
  <svg class="dot {tone}" viewBox="0 0 10 10" aria-hidden="true"><circle cx="5" cy="5" r="4" /></svg>
  {#if wide}
    <span class="text">
      <span class="name">{title}</span>
      <small>{problem ? 'Ver detalhes' : address}</small>
    </span>
  {/if}
</button>

<div
  id="connection"
  class="pop panel"
  popover
  onbeforetoggle={hideUntilPlaced}
  ontoggle={(event) => place(event, anchor, 'right-end')}
>
  <section aria-label="Dispositivo">
    <h2>Dispositivo</h2>
    <DeviceSelector />
  </section>
  <section aria-label="Servidor">
    <h2>Servidor</h2>
    <ServerStatus />
  </section>
</div>

<style>
  .conn { display: flex; flex: none; align-items: center; justify-content: center; gap: 10px; width: 40px; min-height: 40px; padding: 0; font-size: 12px; text-align: left; background: none; border: 0; border-radius: 8px; }
  .conn.wide { width: 100%; justify-content: flex-start; padding: 4px 10px; }
  @media (hover: hover) { .conn:hover { background: var(--raised); } }
  .dot { width: 10px; height: 10px; flex: none; fill: var(--muted); }
  .dot.ok { fill: var(--ok); }
  .dot.bad { fill: var(--bad); }
  .text { display: flex; flex-direction: column; min-width: 0; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .panel { width: 320px; max-height: calc(100vh - 16px); overflow: auto; padding: 0; }
  section { display: flex; flex-direction: column; gap: 6px; padding: 10px 12px; }
  section + section { border-top: 1px solid var(--line); }
  h2 { font-size: 12px; font-weight: 600; color: var(--muted); }
</style>
