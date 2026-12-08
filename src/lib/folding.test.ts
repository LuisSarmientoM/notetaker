import { markdown, markdownLanguage } from '@codemirror/lang-markdown'
import { ensureSyntaxTree } from '@codemirror/language'
import { EditorState } from '@codemirror/state'
import { describe, expect, it } from 'vitest'
import { foldRangeAtLine, noteFolding } from './folding'

function editor(doc: string) {
  const state = EditorState.create({ doc, extensions: [markdown({ base: markdownLanguage }), noteFolding()] })
  ensureSyntaxTree(state, state.doc.length)
  return state
}

function folded(state: EditorState, line: number) {
  const range = foldRangeAtLine(state, line)
  return range && state.sliceDoc(range.from, range.to)
}

describe('folding sections and lists', () => {
  it('folds a heading up to the next heading of the same or higher level', () => {
    const state = editor('# A\ntexto\n## B\nmás\n# C\nfin')
    expect(folded(state, 1)).toBe('\ntexto\n## B\nmás')
    expect(folded(state, 3)).toBe('\nmás')
    expect(folded(state, 5)).toBe('\nfin')
  })

  it('folds a list item with its nested items, and nothing for a flat item', () => {
    const state = editor('- uno\n  - a\n  - b\n- dos\n')
    expect(folded(state, 1)).toBe('\n  - a\n  - b')
    expect(folded(state, 2)).toBeNull()
    expect(folded(state, 4)).toBeNull()
  })

  it('folds nested task items as well', () => {
    const state = editor('- [ ] proyecto\n  - [x] paso 1\n  - [ ] paso 2')
    expect(folded(state, 1)).toBe('\n  - [x] paso 1\n  - [ ] paso 2')
  })

  it('does not fold plain lines or lines outside the document', () => {
    const state = editor('solo texto')
    expect(folded(state, 1)).toBeNull()
    expect(folded(state, 0)).toBeNull()
    expect(folded(state, 9)).toBeNull()
  })
})
