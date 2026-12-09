export type Point = { x: number; y: number }
type Size = { width: number; height: number }

export type MenuEntry = {
  label: string
  run: () => void
  disabled?: boolean
  danger?: boolean
} | null

export function pinMenuEntry(
  title: string, pinned: boolean, setPinned: (title: string, pinned: boolean) => void,
): NonNullable<MenuEntry> {
  return { label: pinned ? 'Desfijar' : 'Fijar', run: () => setPinned(title, !pinned) }
}

export function menuPosition(point: Point, menu: Size, viewport: Size): Point {
  const inset = 8
  const clamp = (value: number, size: number, available: number) =>
    Math.max(inset, Math.min(value, available - size - inset))
  return { x: clamp(point.x, menu.width, viewport.width), y: clamp(point.y, menu.height, viewport.height) }
}

export function nextMenuIndex(key: string, current: number, enabled: readonly boolean[]): number | null {
  const indices = enabled.flatMap((entry, index) => entry ? [index] : [])
  if (!indices.length) return null
  const index = indices.indexOf(current)
  switch (key) {
    case 'Home': return indices[0]
    case 'End': return indices[indices.length - 1]
    case 'ArrowDown': return indices[(index + 1) % indices.length]
    case 'ArrowUp': return indices[index < 0 ? indices.length - 1 : (index - 1 + indices.length) % indices.length]
    default: return null
  }
}

export function opensContextMenu({ key, shiftKey }: { key: string; shiftKey: boolean }): boolean {
  return key === 'ContextMenu' || (key === 'F10' && shiftKey)
}

export function menuAnchor(event: MouseEvent | KeyboardEvent, trigger: HTMLElement, caret?: Point): Point | null {
  if ('key' in event) {
    if (!opensContextMenu(event)) return null
    if (caret) return caret
    const { left, bottom } = trigger.getBoundingClientRect()
    return { x: left, y: bottom }
  }
  return { x: event.clientX, y: event.clientY }
}

export function keepsNativeContextMenu(target: EventTarget | null): boolean {
  return target instanceof Element && Boolean(target.closest('textarea, input:not([type="checkbox"])'))
}
