// O WebKitGTK não tem anchor positioning: o popover nasce escondido e é posicionado junto do botão.

export type Placement = 'below-end' | 'right-end'

const GAP = 6
const MARGIN = 8

/** Para `onbeforetoggle`: esconde até `place` posicionar. */
export function hideUntilPlaced(event: Event) {
  if ((event as ToggleEvent).newState === 'open') (event.currentTarget as HTMLElement).dataset.placing = ''
}

/** Para `ontoggle`: posiciona junto de `anchor` e mostra. */
export function place(event: Event, anchor: HTMLElement | undefined, placement: Placement) {
  const popover = event.currentTarget as HTMLElement
  if ((event as ToggleEvent).newState !== 'open' || !anchor) return
  const a = anchor.getBoundingClientRect()
  const p = popover.getBoundingClientRect()
  let top = placement === 'below-end' ? a.bottom + GAP : a.bottom - p.height
  let left = placement === 'below-end' ? a.right - p.width : a.right + GAP
  top = Math.min(Math.max(MARGIN, top), innerHeight - p.height - MARGIN)
  left = Math.min(Math.max(MARGIN, left), innerWidth - p.width - MARGIN)
  popover.style.top = `${top}px`
  popover.style.left = `${left}px`
  delete popover.dataset.placing
}
