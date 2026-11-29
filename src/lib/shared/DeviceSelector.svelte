<!-- Escolha do dispositivo: "Todos" ou um aparelho. Filtra Overview, Network e Performance. -->
<script lang="ts">
  import { session } from './session.svelte'
  import type { Device } from './types'

  function detail(device: Device) {
    return [device.platform, device.appName].filter(Boolean).join(' · ')
  }

  const connected = $derived(session.devices.filter((d) => d.connected).length)
</script>

<div class="list" role="radiogroup" aria-label="Dispositivo">
  <label class="option">
    <input type="radio" name="device" value={null} bind:group={session.selectedDeviceId} />
    <span class="dot all" aria-hidden="true"></span>
    <span class="name">Todos</span>
    <small>{connected} conectado{connected === 1 ? '' : 's'}</small>
  </label>
  {#each session.devices as device (device.id)}
    <label class="option">
      <input type="radio" name="device" value={device.id} bind:group={session.selectedDeviceId} />
      <span class="dot" class:on={device.connected} aria-hidden="true"></span>
      <span class="name">{device.name ?? device.id}</span>
      <small>{[detail(device), device.connected ? '' : 'desconectado'].filter(Boolean).join(' · ')}</small>
    </label>
  {/each}
</div>

<style>
  .list { display: flex; flex-direction: column; gap: 2px; }
  .option { display: grid; grid-template-columns: 10px minmax(0, 1fr); align-items: center; column-gap: 10px; padding: 6px 8px; border-radius: var(--radius); cursor: pointer; }
  .option:has(:checked) { background: var(--select); }
  @media (hover: hover) { .option:not(:has(:checked)):hover { background: var(--raised); } }
  .option:has(:focus-visible) { outline: 2px solid var(--accent); outline-offset: -2px; }
  input { position: absolute; width: 1px; height: 1px; margin: 0; opacity: 0; pointer-events: none; }
  .dot { width: 8px; height: 8px; border-radius: 50%; border: 1.5px solid var(--muted); }
  .dot.on { background: var(--ok); border-color: var(--ok); }
  .dot.all { border-style: dashed; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  small { grid-column: 2; }
</style>
