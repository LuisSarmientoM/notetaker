import { describe, expect, it } from 'vitest'
import { buildSidebar, expandNoteAncestors, treeLabel } from './sidebar'
import type { NoteSummary } from './api'

const note = (title: string, mtime: number, folder = ''): NoteSummary => ({ title, mtime, folder, source: null })

describe('buildSidebar', () => {
  it('picks only the five newest notes by mtime without reordering the source list', () => {
    const items = [
      note('Ideas sueltas', 40), note('Antigua', 10), note('Desde el CLI', 30),
      note('04-12-2026', 50, 'Diario'), note('Otra', 20), note('Proyecto Atlas', 60, 'Real'),
    ]
    const original = [...items]
    const { recent } = buildSidebar(items)

    expect(recent).toEqual([items[5], items[3], items[0], items[2], items[4]])
    expect(items).toEqual(original)
  })

  it('excludes templates independently of case and depth, but keeps similar or nested folder names', () => {
    const keep = [
      note('Ejemplo', 5, 'Plantillas de ejemplo'), note('Raíz', 4),
      note('Archivo', 3, 'Otros/Plantillas'),
    ]
    const { recent, tree } = buildSidebar([
      ...keep,
      note('Directa', 9, 'Plantillas'), note('Mayúsculas', 8, 'PLANTILLAS'),
      note('Anidada', 7, 'pLaNtIlLaS/sub/profundo'),
    ])

    expect(recent).toEqual(keep)
    expect(tree.folders.map(({ name }) => name)).toEqual(['Otros', 'Plantillas de ejemplo'])
    expect(tree.folders[0].folders[0].notes.map(({ title }) => title)).toEqual(['Archivo'])
    expect(tree.notes.map(({ title }) => title)).toEqual(['Raíz'])
  })

  it('returns empty lists when the vault contains only templates', () => {
    expect(buildSidebar([note('Diario', 1, 'Plantillas')])).toEqual({
      recent: [], tree: { notes: [], folders: [] },
    })
  })
})

describe('expandNoteAncestors', () => {
  it('opens every ancestor of the active note while preserving folders already open', () => {
    const expanded = new Set(['Real'])
    expect(expandNoteAncestors(expanded, 'Diario/2026')).toEqual(new Set(['Real', 'Diario', 'Diario/2026']))
    expect(expanded).toEqual(new Set(['Real']))
  })

  it('does not open invisible template folders or expand anything for a root note', () => {
    const expanded = new Set<string>()
    expect(expandNoteAncestors(expanded, 'PLANTILLAS/sub')).toBe(expanded)
    expect(expandNoteAncestors(expanded, '')).toBe(expanded)
  })
})

describe('treeLabel', () => {
  it('drops the parent folder name prefix inside that folder', () => {
    expect(treeLabel('JDR - Entrega lunes 7 dic', 'JDR')).toBe('Entrega lunes 7 dic')
    expect(treeLabel('jdr – Pagos de pedido', 'Clientes/JDR')).toBe('Pagos de pedido')
  })

  it('keeps titles that do not start with the parent folder name', () => {
    expect(treeLabel('JDR - Avances desde reunión', 'Real')).toBe('JDR - Avances desde reunión')
    expect(treeLabel('JDR', 'JDR')).toBe('JDR')
    expect(treeLabel('JDR - ', 'JDR')).toBe('JDR - ')
    expect(treeLabel('Desde el CLI', '')).toBe('Desde el CLI')
  })
})
