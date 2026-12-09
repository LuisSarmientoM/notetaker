import { markdown, markdownLanguage } from '@codemirror/lang-markdown'
import { EditorSelection, EditorState } from '@codemirror/state'
import { describe, expect, it } from 'vitest'
import { indentListItems, outdentListItems } from './lists'

/** `|` marks the cursor; `‹` and `›` mark a selection. */
function editor(text: string, readOnly = false) {
  const cursor = text.indexOf('|')
  const selection = cursor >= 0
    ? EditorSelection.single(cursor)
    : EditorSelection.single(text.indexOf('‹'), text.indexOf('›') - 1)
  const doc = text.replace(/[|‹›]/gu, '')
  return EditorState.create({ doc, selection, extensions: [markdown({ base: markdownLanguage }), EditorState.readOnly.of(readOnly)] })
}

function run(command: typeof indentListItems, state: EditorState) {
  const spec = command(state)
  if (!spec) return null
  const next = state.update(spec).state
  return { doc: next.doc.toString(), head: next.selection.main.head }
}

describe('indenting list items', () => {
  it('nests a bullet under the previous item, aligned to its text', () => {
    expect(run(indentListItems, editor('- uno\n- d|os'))).toEqual({ doc: '- uno\n  - dos', head: 11 })
  })

  it('aligns under an ordered parent and restarts the sublist at 1', () => {
    expect(run(indentListItems, editor('1. uno\n2. |dos'))?.doc).toBe('1. uno\n   1. dos')
  })

  it('continues the numbering of an existing sublist', () => {
    expect(run(indentListItems, editor('1. uno\n   1. a\n2. |b'))?.doc).toBe('1. uno\n   1. a\n   2. b')
  })

  it('carries the item\'s own children along', () => {
    expect(run(indentListItems, editor('- uno\n- d|os\n  - hijo\n    - nieto\n- tres'))?.doc)
      .toBe('- uno\n  - dos\n    - hijo\n      - nieto\n- tres')
  })

  it('keeps tasks as tasks', () => {
    expect(run(indentListItems, editor('- [ ] uno\n- [x] |dos'))?.doc).toBe('- [ ] uno\n  - [x] dos')
  })

  it('indents every item in a selection once', () => {
    expect(run(indentListItems, editor('- uno\n- ‹dos\n- tres›'))?.doc).toBe('- uno\n  - dos\n  - tres')
  })

  it('consumes Tab without changes on the first item of a list', () => {
    const state = editor('- |uno\n- dos')
    expect(indentListItems(state)).toEqual({})
  })

  it('leaves Tab alone outside lists, in code and in read-only notes', () => {
    expect(indentListItems(editor('texto |normal'))).toBeNull()
    expect(indentListItems(editor('```\n- uno\n- |dos\n```'))).toBeNull()
    expect(indentListItems(editor('- uno\n- |dos', true))).toBeNull()
  })
})

describe('outdenting list items', () => {
  it('moves a nested bullet back to its parent level', () => {
    expect(run(outdentListItems, editor('- uno\n  - |dos'))).toEqual({ doc: '- uno\n- dos', head: 8 })
  })

  it('renumbers an ordered item after its new previous sibling', () => {
    expect(run(outdentListItems, editor('1. uno\n   1. |a'))?.doc).toBe('1. uno\n2. a')
  })

  it('carries children along when outdenting', () => {
    expect(run(outdentListItems, editor('- uno\n  - |dos\n    - hijo'))?.doc).toBe('- uno\n- dos\n  - hijo')
  })

  it('consumes Shift+Tab without changes at the top level', () => {
    expect(outdentListItems(editor('- |uno'))).toEqual({})
  })

  it('leaves Shift+Tab alone outside lists', () => {
    expect(outdentListItems(editor('|texto'))).toBeNull()
  })
})
