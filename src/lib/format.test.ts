import { history, undo } from '@codemirror/commands'
import { markdown, markdownLanguage } from '@codemirror/lang-markdown'
import { EditorState } from '@codemirror/state'
import { describe, expect, it } from 'vitest'
import { toggleInline, toggleLine } from './format'

function state(doc: string, anchor: number, head = anchor, readOnly = false) {
  return EditorState.create({
    doc, selection: { anchor, head },
    extensions: [markdown({ base: markdownLanguage }), EditorState.readOnly.of(readOnly), history()],
  })
}

describe('toggleInline', () => {
  it.each([
    ['bold', '**', '**'], ['italic', '*', '*'], ['strike', '~~', '~~'],
    ['code', '`', '`'], ['link', '[[', ']]'],
  ] as const)('toggles %s around the selection or word', (kind, open, close) => {
    const start = state('hola mundo', 10, 5)
    const wrapped = start.update(toggleInline(start, kind))
    expect(wrapped.newDoc.toString()).toBe(`hola ${open}mundo${close}`)
    expect(wrapped.newSelection.main.anchor).toBe(10 + open.length)
    expect(wrapped.newSelection.main.head).toBe(5 + open.length)
    const unwrapped = wrapped.state.update(toggleInline(wrapped.state, kind))
    expect(unwrapped.newDoc.toString()).toBe('hola mundo')
    expect(unwrapped.newSelection.eq(start.selection)).toBe(true)

    const word = state('hola mundo', 7)
    const wordWrap = word.update(toggleInline(word, kind))
    expect(wordWrap.newDoc.toString()).toBe(wrapped.newDoc.toString())
    expect(wordWrap.newSelection.main.anchor).toBe(7 + open.length)
    expect(wordWrap.newSelection.main.empty).toBe(true)
    expect(wordWrap.state.update(toggleInline(wordWrap.state, kind)).newDoc.toString()).toBe('hola mundo')

    const entire = state(`${open}mundo${close}`, 0, open.length + 5 + close.length)
    const entireUnwrapped = entire.update(toggleInline(entire, kind))
    expect(entireUnwrapped.newDoc.toString()).toBe('mundo')
    expect(entireUnwrapped.newSelection.eq(state('mundo', 0, 5).selection)).toBe(true)

    const empty = state(' ', 1)
    const emptyWrap = empty.update(toggleInline(empty, kind))
    expect(emptyWrap.newDoc.toString()).toBe(` ${open}${close}`)
    expect(emptyWrap.newSelection.main.anchor).toBe(1 + open.length)
    expect(emptyWrap.newSelection.main.empty).toBe(true)
    expect(emptyWrap.state.update(toggleInline(emptyWrap.state, kind)).newDoc.toString()).toBe(' ')
  })

  it('applies italic inside bold without removing its delimiters', () => {
    const start = state('**mundo**', 4)
    const italic = start.update(toggleInline(start, 'italic'))
    expect(italic.newDoc.toString()).toBe('***mundo***')
    expect(italic.state.update(toggleInline(italic.state, 'italic')).newDoc.toString()).toBe('**mundo**')
  })

  it('does not edit a read-only state', () => {
    const locked = state('hola', 2, 2, true)
    const result = locked.update(toggleInline(locked, 'bold'))
    expect(result.docChanged).toBe(false)
    expect(result.newSelection.eq(locked.selection)).toBe(true)
  })
})

describe('toggleLine', () => {
  it.each([
    ['h1', '# '], ['h2', '## '], ['h3', '### '], ['list', '- '], ['task', '- [ ] '],
  ] as const)('toggles %s on each covered line without changing the unselected next line', (kind, marker) => {
    const start = state('  hola\nmundo\notro', 13, 0)
    const styled = start.update(toggleLine(start, kind))
    expect(styled.newDoc.toString()).toBe(`  ${marker}hola\n${marker}mundo\notro`)
    expect(styled.newSelection.main.anchor).toBe(13 + marker.length * 2)
    expect(styled.newSelection.main.head).toBe(0)
    const plain = styled.state.update(toggleLine(styled.state, kind))
    expect(plain.newDoc.toString()).toBe(start.doc.toString())
    expect(plain.newSelection.eq(start.selection)).toBe(true)
  })

  it('replaces different prefixes and removes matching prefixes independently', () => {
    const doc = '  # Hola\n* [X] Tres\n3) cuatro\ncinco'
    const start = state(doc, 0, doc.length)
    const task = start.update(toggleLine(start, 'task'))
    expect(task.newDoc.toString()).toBe('  - [ ] Hola\nTres\n- [ ] cuatro\n- [ ] cinco')
    expect(task.newSelection.main.to).toBe(task.newDoc.length)

    const list = start.update(toggleLine(start, 'list'))
    expect(list.newDoc.toString()).toBe('  - Hola\n- Tres\ncuatro\n- cinco')
  })

  it('handles an empty line and places the cursor after the prefix', () => {
    const start = state('', 0)
    const result = start.update(toggleLine(start, 'h2'))
    expect(result.newDoc.toString()).toBe('## ')
    expect(result.newSelection.main.anchor).toBe(3)
  })

  it('undoes multiline formatting in one step without undoing adjacent typing', () => {
    const start = state('hola\nmundo', 0, 10)
    const typed = start.update({ changes: { from: 10, insert: '!' }, userEvent: 'input.type' }).state
    const formatted = typed.update(toggleLine(typed, 'h1')).state
    expect(formatted.doc.toString()).toBe('# hola\n# mundo!')

    let restored = formatted
    expect(undo({ state: restored, dispatch: (transaction) => { restored = transaction.state } })).toBe(true)
    expect(restored.doc.toString()).toBe('hola\nmundo!')
    expect(restored.selection.eq(typed.selection)).toBe(true)
  })

  it('does not edit a read-only state', () => {
    const locked = state('hola', 2, 2, true)
    const result = locked.update(toggleLine(locked, 'h1'))
    expect(result.docChanged).toBe(false)
    expect(result.newSelection.eq(locked.selection)).toBe(true)
  })
})
