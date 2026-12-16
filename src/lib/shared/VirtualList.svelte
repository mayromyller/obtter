<!-- Lista com linhas de altura fixa. Segue o fim enquanto a rolagem estiver nele. -->
<script lang="ts" generics="T extends { seq: number }">
  import { tick, type Snippet } from 'svelte'

  let {
    items,
    rowHeight = 26,
    row,
    following = $bindable(true),
  }: { items: T[]; rowHeight?: number; row: Snippet<[T]>; following?: boolean } = $props()

  const OVERSCAN = 8
  let viewport: HTMLDivElement
  let scrollTop = $state(0)
  let height = $state(0)

  const first = $derived(Math.max(0, Math.floor(scrollTop / rowHeight) - OVERSCAN))
  const visible = $derived(items.slice(first, first + Math.ceil(height / rowHeight) + OVERSCAN * 2))

  function onScroll() {
    scrollTop = viewport.scrollTop
    following = viewport.scrollHeight - viewport.scrollTop - viewport.clientHeight < rowHeight / 2
  }

  // Fora do fim, mantém a mesma linha no topo mesmo que itens antigos sejam descartados.
  let previous: T[] = []
  $effect.pre(() => {
    const next = items
    const old = previous
    previous = next
    if (!viewport || following) return
    const index = Math.floor(viewport.scrollTop / rowHeight)
    const anchor = old[index]?.seq
    if (anchor === undefined) return
    const moved = next.findIndex((item) => item.seq === anchor)
    if (moved < 0 || moved === index) return
    const target = viewport.scrollTop + (moved - index) * rowHeight
    tick().then(() => (viewport.scrollTop = target))
  })

  $effect(() => {
    items
    height
    if (following) tick().then(() => (viewport.scrollTop = viewport.scrollHeight))
  })

  /** Volta a seguir o fim. */
  export function scrollToEnd() {
    following = true
    viewport.scrollTop = viewport.scrollHeight
  }

  export function scrollToIndex(index: number) {
    const top = index * rowHeight
    if (top < viewport.scrollTop) viewport.scrollTop = top
    else if (top + rowHeight > viewport.scrollTop + viewport.clientHeight) {
      viewport.scrollTop = top + rowHeight - viewport.clientHeight
    }
  }
</script>

<div class="viewport" bind:this={viewport} bind:clientHeight={height} onscroll={onScroll}>
  <div style:height="{items.length * rowHeight}px">
    <div style:transform="translateY({first * rowHeight}px)">
      {#each visible as item (item.seq)}
        <div style:height="{rowHeight}px">{@render row(item)}</div>
      {/each}
    </div>
  </div>
</div>

<style>
  .viewport { flex: 1; min-height: 0; overflow: auto; overflow-anchor: none; }
</style>
