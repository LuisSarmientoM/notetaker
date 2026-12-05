import { describe, expect, it } from 'vitest'
import { closeNoteTab, openNoteTab, renameNoteTab } from './noteTabs'

describe('openNoteTab', () => {
  it('keeps previously opened notes in order when another note opens', () => {
    expect(openNoteTab(openNoteTab([], 'Ideas'), 'Diario')).toEqual(['Ideas', 'Diario'])
  })

  it('reuses the existing tab when a link uses different capitalization', () => {
    expect(openNoteTab(['Ideas', 'Diario'], 'IDEAS')).toEqual(['Ideas', 'Diario'])
  })
})

describe('closeNoteTab', () => {
  it('selects the neighboring tab on the right, or on the left at the end', () => {
    const tabs = ['Ideas', 'Diario', 'Lecturas']
    expect(closeNoteTab(tabs, 'diario')).toEqual({ remaining: ['Ideas', 'Lecturas'], neighbor: 'Lecturas' })
    expect(closeNoteTab(tabs, 'Lecturas')).toEqual({ remaining: ['Ideas', 'Diario'], neighbor: 'Diario' })
  })

  it('leaves no selected tab when closing the last note and ignores absent tabs', () => {
    expect(closeNoteTab(['Ideas'], 'Ideas')).toEqual({ remaining: [], neighbor: null })
    expect(closeNoteTab(['Ideas'], 'Diario')).toEqual({ remaining: ['Ideas'], neighbor: null })
  })
})

describe('renameNoteTab', () => {
  it('retitles an open note in place, including a case-only rename, without opening absent notes', () => {
    const tabs = ['Ideas', 'Diario']
    expect(renameNoteTab(tabs, 'IDEAS', 'Apuntes')).toEqual(['Apuntes', 'Diario'])
    expect(renameNoteTab(tabs, 'Ideas', 'IDEAS')).toEqual(['IDEAS', 'Diario'])
    expect(renameNoteTab(tabs, 'Lecturas', 'Archivo')).toEqual(tabs)
  })
})
