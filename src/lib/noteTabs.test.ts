import { describe, expect, it } from 'vitest'
import { addNoteTab, closeNoteTabs, navigateNoteTab, renameNoteTabs } from './noteTabs'

const ideas = { id: 1, title: 'Ideas' }
const diario = { id: 2, title: 'Diario' }
const empty = { id: 3, title: null }

describe('explicit note tabs', () => {
  it('opens the first note in the workspace, then reuses the same tab for later notes', () => {
    const first = navigateNoteTab([], 1, 'Ideas')
    expect(first).toEqual([ideas])
    expect(navigateNoteTab(first, 1, 'Diario')).toEqual([{ id: 1, title: 'Diario' }])
    expect(first).toEqual([ideas])
  })

  it('creates a blank tab explicitly that can be filled without replacing the previous note', () => {
    const tabs = addNoteTab([ideas, diario], empty.id)
    expect(tabs).toEqual([ideas, diario, empty])
    expect(navigateNoteTab(tabs, empty.id, 'Lecturas')).toEqual([ideas, diario, { id: 3, title: 'Lecturas' }])
  })

  it('gives independently opened tabs stable identities even if they show the same note', () => {
    const tabs = navigateNoteTab(addNoteTab([ideas], 2), 2, 'Ideas')
    expect(tabs).toEqual([ideas, { id: 2, title: 'Ideas' }])
    expect(closeNoteTabs(tabs, [2], 2)).toEqual({ remaining: [ideas], selected: ideas })
  })

  it('closes the selected tab, choosing the tab on the right or the one on the left at the end', () => {
    const tabs = [ideas, diario, empty]
    expect(closeNoteTabs(tabs, [2], 2)).toEqual({ remaining: [ideas, empty], selected: empty })
    expect(closeNoteTabs(tabs, [3], 3)).toEqual({ remaining: [ideas, diario], selected: diario })
  })

  it('closing the last tab leaves an empty workspace; closing again has no effect', () => {
    const last = closeNoteTabs([ideas], [1], 1)
    expect(last).toEqual({ remaining: [], selected: null })
    expect(closeNoteTabs(last.remaining, [], null)).toEqual(last)
    expect(closeNoteTabs([ideas], [9], 1)).toEqual({ remaining: [ideas], selected: ideas })
  })

  it('keeps the current tab when closing another tab, including when its note is also open', () => {
    expect(closeNoteTabs([ideas, diario, { id: 3, title: 'Ideas' }], [3], 1)).toEqual({
      remaining: [ideas, diario], selected: ideas,
    })
  })

  it('can remove a missing neighbor without losing the next live tab', () => {
    expect(closeNoteTabs([ideas, diario, empty], [1, 2], 1)).toEqual({ remaining: [empty], selected: empty })
  })

  it('retitles all tabs for a renamed note without changing any tab identity', () => {
    const tabs = [ideas, diario, { id: 3, title: 'Ideas' }, { id: 4, title: null }]
    expect(renameNoteTabs(tabs, 'IDEAS', 'Apuntes')).toEqual([
      { id: 1, title: 'Apuntes' }, diario, { id: 3, title: 'Apuntes' }, { id: 4, title: null },
    ])
    expect(renameNoteTabs(tabs, 'Lecturas', 'Archivo')).toEqual(tabs)
  })
})
