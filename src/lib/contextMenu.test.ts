import { describe, expect, it } from 'vitest'
import { menuPosition, nextMenuIndex, opensContextMenu, pinMenuEntry } from './contextMenu'

it('offers Fijar or Desfijar for the note and dispatches the requested state', () => {
  const calls: [string, boolean][] = []
  const toggle = (title: string, pinned: boolean) => calls.push([title, pinned])
  const pin = pinMenuEntry('Álbum', false, toggle)
  const unpin = pinMenuEntry('Álbum', true, toggle)
  expect([pin.label, unpin.label]).toEqual(['Fijar', 'Desfijar'])
  expect(calls).toEqual([])
  pin.run()
  unpin.run()
  expect(calls).toEqual([['Álbum', true], ['Álbum', false]])
})

describe('menuPosition', () => {
  const viewport = { width: 800, height: 600 }
  const menu = { width: 150, height: 240 }

  it('opens at the pointer when the menu fits', () => {
    expect(menuPosition({ x: 80, y: 150 }, menu, viewport)).toEqual({ x: 80, y: 150 })
  })

  it('clamps to all viewport edges', () => {
    expect(menuPosition({ x: 795, y: 598 }, menu, viewport)).toEqual({ x: 642, y: 352 })
    expect(menuPosition({ x: -100, y: -50 }, menu, viewport)).toEqual({ x: 8, y: 8 })
    expect(menuPosition({ x: 80, y: 150 }, { width: 900, height: 700 }, viewport)).toEqual({ x: 8, y: 8 })
  })
})

describe('menu keyboard navigation', () => {
  const enabled = [false, true, false, true, false, true]

  it('starts at first/last enabled item and skips disabled entries and separators', () => {
    expect(nextMenuIndex('ArrowDown', -1, enabled)).toBe(1)
    expect(nextMenuIndex('ArrowUp', -1, enabled)).toBe(5)
    expect(nextMenuIndex('ArrowDown', 1, enabled)).toBe(3)
    expect(nextMenuIndex('ArrowUp', 3, enabled)).toBe(1)
  })

  it('wraps, honors Home/End, and ignores keys that do not navigate', () => {
    expect(nextMenuIndex('ArrowDown', 5, enabled)).toBe(1)
    expect(nextMenuIndex('ArrowUp', 1, enabled)).toBe(5)
    expect(nextMenuIndex('Home', 3, enabled)).toBe(1)
    expect(nextMenuIndex('End', 3, enabled)).toBe(5)
    expect(nextMenuIndex('Enter', 3, enabled)).toBeNull()
    expect(nextMenuIndex('ArrowDown', -1, [false])).toBeNull()
  })

  it('recognizes both keyboard menu shortcuts', () => {
    expect(opensContextMenu({ key: 'F10', shiftKey: true })).toBe(true)
    expect(opensContextMenu({ key: 'ContextMenu', shiftKey: false })).toBe(true)
    expect(opensContextMenu({ key: 'F10', shiftKey: false })).toBe(false)
    expect(opensContextMenu({ key: 'ArrowDown', shiftKey: true })).toBe(false)
  })
})
