<!-- Ícones de traço do design (24 × 24, traço 1,8). O conteúdo é fixo, nunca vem de fora. -->
<script lang="ts" module>
  const ICONS = {
    panel: '<rect x="3.5" y="5" width="17" height="14" rx="2"/><path d="M9.5 5v14"/>',
    grid: '<rect x="4" y="4" width="7" height="16" rx="1.5"/><rect x="14" y="4" width="6" height="7" rx="1.5"/><rect x="14" y="14" width="6" height="6" rx="1.5"/>',
    net: '<path d="M7 4v16M7 4 3 8M7 4l4 4M17 20V4m0 16-4-4m4 4 4-4"/>',
    perf: '<path d="M3 12h4l3-8 4 16 3-8h4"/>',
    logs: '<path d="M4 6h16M4 12h10M4 18h13"/>',
    search: '<circle cx="11" cy="11" r="6.5"/><path d="m16 16 4.5 4.5"/>',
    trash: '<path d="M4 7h16M9 7V4h6v3m3 0-1 13H7L6 7"/>',
    copy: '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V5a1 1 0 0 1 1-1h9"/>',
    theme: '<circle cx="12" cy="12" r="8"/><path d="M12 4v16a8 8 0 0 0 0-16z" fill="currentColor"/>',
    info: '<circle cx="12" cy="12" r="8.5"/><path d="M12 11v5M12 8v.1"/>',
    alert: '<path d="M12 4 2.5 20h19zM12 10v4m0 3v.1"/>',
    clock: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
  } as const

  export type IconName = keyof typeof ICONS
</script>

<script lang="ts">
  let { name, size = 15 }: { name: IconName; size?: number } = $props()
</script>

<svg
  class="icon"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true">{@html ICONS[name]}</svg>

<style>
  .icon { flex: none; }
</style>
