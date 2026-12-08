import { describe, expect, it } from 'vitest'
import { formatShortcut, shortcutForEvent, shortcutModifier, shortcutGroups } from './shortcuts'

const pressed = (key: string, mods: Partial<KeyboardEvent> = {}) => ({
  key, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...mods,
})

describe('calendar shortcut', () => {
  it('opens the calendar with Cmd/Ctrl+Shift+C', () => {
    expect(shortcutForEvent(pressed('C', { metaKey: true, shiftKey: true }))).toBe('calendar')
    expect(shortcutForEvent(pressed('C', { ctrlKey: true, shiftKey: true }))).toBe('calendar')
  })

  it('leaves Cmd/Ctrl+C to copy', () => {
    expect(shortcutForEvent(pressed('c', { metaKey: true }))).toBeUndefined()
    expect(shortcutForEvent(pressed('c', { ctrlKey: true }))).toBeUndefined()
  })
})

describe('shortcut help', () => {
  it.each([
    ['MacIntel', '', '⌘'],
    ['', 'Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)', '⌘'],
    ['Win32', 'Mozilla/5.0 (Windows NT 10.0)', 'Ctrl'],
    ['Linux x86_64', '', 'Ctrl'],
    ['', 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)', 'Ctrl'],
  ])('chooses the modifier for %j / %j', (platform, userAgent, modifier) => {
    expect(shortcutModifier(platform, userAgent)).toBe(modifier)
  })

  it('formats the same key for macOS and other platforms', () => {
    expect(formatShortcut('?', '⌘')).toBe('⌘?')
    expect(formatShortcut('?', 'Ctrl')).toBe('Ctrl+?')
    expect(formatShortcut('t', 'Ctrl')).toBe('Ctrl+T')
    expect(formatShortcut('Shift+T', '⌘')).toBe('⌘⇧T')
    expect(formatShortcut('Shift+T', 'Ctrl')).toBe('Ctrl+Shift+T')
  })

  it('describes the reading toggle in shortcut help', () => {
    expect(shortcutGroups[0].shortcuts.find(({ key }) => key === 'e')).toEqual({
      key: 'e', description: 'Alternar entre vista en vivo y lectura',
    })
  })

  it('lists every requested key in its group', () => {
    expect(shortcutGroups.map(({ title, shortcuts }) => [title, shortcuts.map(({ key }) => key)])).toEqual([
      ['General', ['n', 'k', 'e', 'b', 'Shift+O', '\\', 'd', 'Shift+C', 't', 'Shift+T', 'w', '?']],
      ['Editor', ['[[', '#', 'Tab', 'Pegar imagen', '▾ en el margen', 'Tab/⇧Tab en listas']],
      ['Pestañas de notas', ['←/→', 'Inicio/Fin', 'Enter/Espacio', 'Supr']],
      ['Búsqueda', ['↑/↓', 'Enter', 'Tab', 'Esc']],
    ])
  })
})

describe('outline shortcut', () => {
  it('opens the outline only with Cmd/Ctrl+Shift+O and describes it in shortcut help', () => {
    expect(shortcutForEvent(pressed('O', { metaKey: true, shiftKey: true }))).toBe('outline')
    expect(shortcutForEvent(pressed('O', { ctrlKey: true, shiftKey: true }))).toBe('outline')
    expect(shortcutForEvent(pressed('o', { metaKey: true }))).toBeUndefined()
    expect(shortcutForEvent(pressed('O', { shiftKey: true }))).toBeUndefined()
    expect(shortcutForEvent(pressed('O', { ctrlKey: true, shiftKey: true, altKey: true }))).toBeUndefined()
    expect(shortcutGroups[0].shortcuts.find(({ key }) => key === 'Shift+O')).toEqual({
      key: 'Shift+O', description: 'Esquema de la nota',
    })
  })
})

describe('split shortcut', () => {
  it('maps an unshifted backslash with either primary modifier and lists it in help', () => {
    expect(shortcutForEvent(pressed('\\', { metaKey: true }))).toBe('split')
    expect(shortcutForEvent(pressed('\\', { ctrlKey: true }))).toBe('split')
    expect(shortcutForEvent(pressed('\\'))).toBeUndefined()
    expect(shortcutForEvent(pressed('\\', { ctrlKey: true, shiftKey: true }))).toBeUndefined()
    expect(shortcutForEvent(pressed('\\', { metaKey: true, altKey: true }))).toBeUndefined()
    expect(formatShortcut('\\', '⌘')).toBe('⌘\\')
    expect(formatShortcut('\\', 'Ctrl')).toBe('Ctrl+\\')
    expect(shortcutGroups[0].shortcuts.find(({ key }) => key === '\\')).toEqual({
      key: '\\', description: 'Dividir la vista',
    })
  })
})

describe('shortcutForEvent', () => {
  it('opens tasks only with an unshifted, non-Alt primary modifier', () => {
    expect(shortcutForEvent(pressed('t', { metaKey: true }))).toBe('tasks')
    expect(shortcutForEvent(pressed('T', { ctrlKey: true }))).toBe('tasks')
    expect(shortcutForEvent(pressed('t'))).toBeUndefined()
    expect(shortcutForEvent(pressed('T', { metaKey: true, shiftKey: true }))).not.toBe('tasks')
    expect(shortcutForEvent(pressed('t', { ctrlKey: true, altKey: true }))).toBeUndefined()
  })

  it('opens a blank tab and closes a tab without changing the unshifted tasks shortcut', () => {
    expect(shortcutForEvent(pressed('T', { metaKey: true, shiftKey: true }))).toBe('newTab')
    expect(shortcutForEvent(pressed('T', { ctrlKey: true, shiftKey: true }))).toBe('newTab')
    expect(shortcutForEvent(pressed('w', { metaKey: true }))).toBe('closeTab')
    expect(shortcutForEvent(pressed('w', { ctrlKey: true }))).toBe('closeTab')
    expect(shortcutForEvent(pressed('w'))).toBeUndefined()
    expect(shortcutForEvent(pressed('W', { metaKey: true, shiftKey: true }))).toBeUndefined()
    expect(shortcutForEvent(pressed('w', { ctrlKey: true, altKey: true }))).toBeUndefined()
  })

  it('accepts ? as well as the shifted slash layout, but no Alt variant', () => {
    expect(shortcutForEvent(pressed('?', { metaKey: true, shiftKey: true }))).toBe('help')
    expect(shortcutForEvent(pressed('?', { ctrlKey: true }))).toBe('help')
    expect(shortcutForEvent(pressed('/', { ctrlKey: true, shiftKey: true }))).toBe('help')
    expect(shortcutForEvent(pressed('/', { metaKey: true }))).toBeUndefined()
    expect(shortcutForEvent(pressed('?', { shiftKey: true }))).toBeUndefined()
    expect(shortcutForEvent(pressed('?', { ctrlKey: true, altKey: true }))).toBeUndefined()
  })

  it.each([
    ['n', 'newNote'], ['k', 'search'], ['e', 'preview'], ['b', 'sidebar'], ['d', 'daily'],
  ])('preserves the existing global shortcut %s and its modifier rules', (key, action) => {
    expect(shortcutForEvent(pressed(key, { metaKey: true }))).toBe(action)
    expect(shortcutForEvent(pressed(key, { ctrlKey: true }))).toBe(action)
    expect(shortcutForEvent(pressed(key))).toBeUndefined()
    expect(shortcutForEvent(pressed(key, { metaKey: true, shiftKey: true }))).toBeUndefined()
    expect(shortcutForEvent(pressed(key, { ctrlKey: true, altKey: true }))).toBeUndefined()
  })
})
