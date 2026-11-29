<script lang="ts">
  import { onMount } from 'svelte'
  import Icon from '../shared/Icon.svelte'
  import Note from '../shared/Note.svelte'
  import { session } from '../shared/session.svelte'
  import DevicePerformance from './DevicePerformance.svelte'
  import { WINDOWS } from './metrics'
  import { perf } from './store.svelte'

  const CONFIRM_MS = 3000

  let now = $state(Date.now())
  let confirmingClear = $state(false)
  let confirmTimer: ReturnType<typeof setTimeout>

  onMount(() => {
    const timer = setInterval(() => (now = Date.now()), 500)
    return () => {
      clearInterval(timer)
      clearTimeout(confirmTimer)
    }
  })

  // Em "Todos": os conectados primeiro; dos desconectados, só os com amostras na janela.
  // Os outros continuam acessíveis pelo seletor.
  const devices = $derived.by(() => {
    if (session.selectedDeviceId) return session.devices.filter((d) => d.id === session.selectedDeviceId)
    const recent = (id: string) => (perf.series[id]?.at(-1)?.at ?? 0) >= now - perf.windowMs
    return [
      ...session.devices.filter((d) => d.connected),
      ...session.devices.filter((d) => !d.connected && recent(d.id)),
    ]
  })
  const hasSamples = $derived(devices.some((d) => perf.series[d.id]?.length))

  /** O primeiro clique pede confirmação; o segundo limpa. */
  function clear() {
    clearTimeout(confirmTimer)
    if (!confirmingClear) {
      confirmingClear = true
      confirmTimer = setTimeout(() => (confirmingClear = false), CONFIRM_MS)
      return
    }
    confirmingClear = false
    perf.clear(session.selectedDeviceId)
  }
</script>

<div class="view">
  <div class="head">
    <h1>Performance</h1>
    <span class="spacer"></span>
    <div class="windows" role="group" aria-label="Janela de tempo">
      {#each WINDOWS as option (option.ms)}
        <button aria-pressed={perf.windowMs === option.ms} onclick={() => (perf.windowMs = option.ms)}>{option.label}</button>
      {/each}
    </div>
    <button class="btn" class:danger={confirmingClear} onclick={clear} disabled={!hasSamples}>
      <Icon name="trash" />{confirmingClear ? 'Confirmar limpeza' : 'Limpar'}
    </button>
  </div>

  <div class="content">
    {#each devices as device (device.id)}
      {@const samples = perf.series[device.id] ?? []}
      <DevicePerformance
        {device}
        {samples}
        now={Math.max(now, samples.at(-1)?.at ?? 0)}
        windowMs={perf.windowMs}
        connectedSince={perf.connectedSince[device.id] ?? null}
      />
    {:else}
      <Note title="Nenhum dispositivo conectado" text="No app, chame Obtter.connect() no início do arquivo de entrada." />
    {/each}
  </div>
</div>

<style>
  .view { flex: 1; display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .head { display: flex; flex: none; flex-wrap: wrap; align-items: center; gap: 12px; padding: 10px 16px; border-bottom: 1px solid var(--line); }
  h1 { font-size: 15px; font-weight: 600; }
  .windows { display: flex; gap: 2px; padding: 2px; background: var(--bg); border: 1px solid var(--line); border-radius: 8px; }
  .windows button { height: 26px; padding: 0 12px; background: none; border: 0; border-radius: var(--radius); }
  .windows button[aria-pressed='true'] { background: var(--raised); font-weight: 600; }
  .content { flex: 1; overflow: auto; display: flex; flex-direction: column; gap: 28px; padding: 16px; }
</style>
