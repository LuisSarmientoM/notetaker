import { describe, expect, it } from 'vitest'
import { buildNoteTree, folderAncestors } from './tree'

const note = (title: string, folder = '') => ({ title, folder, source: null })

describe('buildNoteTree', () => {
  it('counts every note once in each ancestor, not in sibling folders', () => {
    const tree = buildNoteTree([
      note('Deep', 'Diario/2026/Diciembre'),
      note('Nested', 'Diario/2026'),
      note('Direct', 'Diario'),
      note('Other', 'Real'),
      note('Root'),
    ])

    const [diario, real] = tree.folders
    expect([diario.noteCount, diario.folders[0].noteCount, diario.folders[0].folders[0].noteCount, real.noteCount])
      .toEqual([3, 2, 1, 1])
    expect(tree.notes.map(({ title }) => title)).toEqual(['Root'])
  })

  it('preserves Spanish alphabetical order for folders and notes at every level', () => {
    const tree = buildNoteTree([
      note('Zeta'), note('Álbum'), note('Zeta de carpeta', 'Beta'),
      note('Álbum de carpeta', 'Beta'), note('Primera', 'Árbol'),
      note('Z', 'Beta/Zeta'), note('A', 'Beta/Álbum'),
    ])
    expect(tree.folders.map(({ name }) => name)).toEqual(['Árbol', 'Beta'])
    expect(tree.notes.map(({ title }) => title)).toEqual(['Álbum', 'Zeta'])
    expect(tree.folders[1].folders.map(({ name }) => name)).toEqual(['Álbum', 'Zeta'])
    expect(tree.folders[1].notes.map(({ title }) => title)).toEqual(['Álbum de carpeta', 'Zeta de carpeta'])
  })
})

describe('folderAncestors', () => {
  it('returns the full paths in order and no ancestors for a root note', () => {
    expect(folderAncestors('Diario/2026/Diciembre')).toEqual(['Diario', 'Diario/2026', 'Diario/2026/Diciembre'])
    expect(folderAncestors('')).toEqual([])
  })
})
