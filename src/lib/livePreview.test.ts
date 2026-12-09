import { markdown, markdownLanguage } from '@codemirror/lang-markdown'
import { syntaxTree } from '@codemirror/language'
import { EditorSelection, EditorState } from '@codemirror/state'
import { describe, expect, it } from 'vitest'
import { collectBlocks, collectInline, parseEditorMode, parseTaskLine, tableBlockAt, toggleTaskChange } from './livePreview'

function editor(doc: string, selection = EditorSelection.single(0), readOnly = false) {
  return EditorState.create({
    doc, selection,
    extensions: [markdown({ base: markdownLanguage }), EditorState.allowMultipleSelections.of(true), EditorState.readOnly.of(readOnly)],
  })
}

function inline(state: EditorState) {
  return collectInline(state, [{ from: 0, to: state.doc.length }])
}

describe('live inline decorations', () => {
  it('hides markdown syntax, not its content, and keeps the wiki link target', () => {
    const state = editor('\n## **fuerte** *énfasis* _también_ `código` [[ Note ]] [texto](https://example.org)')
    const { hidden, headings, wikiLinks } = inline(state)
    expect(hidden.map(({ from, to }) => state.sliceDoc(from, to))).toEqual([
      '## ', '**', '**', '*', '*', '_', '_', '`', '`', '[[', ']]', '[', '](https://example.org)',
    ])
    expect(headings).toEqual([{ from: 1, level: 2 }])
    expect(wikiLinks).toEqual([{ from: state.doc.toString().indexOf('[['), to: state.doc.toString().indexOf(']]') + 2, title: 'Note' }])
  })

  it('leaves all lines touched by any selection raw, including a selection endpoint on a new line', () => {
    const doc = '**a**\n# b\n_c_\n## d\n*e*\n- [ ] tarea\n[[Note]]'
    const state = editor(doc, EditorSelection.create([
      EditorSelection.cursor(2),
      EditorSelection.range(doc.indexOf('# b'), doc.indexOf('## d')),
      EditorSelection.cursor(doc.indexOf('tarea')),
      EditorSelection.cursor(doc.indexOf('Note')),
    ]))
    const { hidden, headings, tasks, wikiLinks } = inline(state)
    expect(hidden).toEqual([{ from: doc.indexOf('*e*'), to: doc.indexOf('*e*') + 1 }, { from: doc.indexOf('*e*') + 2, to: doc.indexOf('*e*') + 3 }])
    expect(headings).toEqual([])
    expect(tasks).toEqual([])
    expect(wikiLinks.map(({ title }) => title)).toEqual(['Note'])
  })

  it('does not hide markup or put tasks or links inside fenced code', () => {
    const state = editor('\n~~~\n# heading\n**bold** [[Note]] [a](b)\n- [x] tarea\n~~~\n```\n_a_\n```')
    expect(inline(state)).toEqual({ hidden: [], headings: [], tasks: [], wikiLinks: [], rules: [] })
  })

  it('decorates only the visible ranges, even when they are disjoint', () => {
    const state = editor('\n# uno\n# dos\n# tres')
    const { hidden, headings } = collectInline(state, [2, 4].map((n) => state.doc.line(n)))
    expect(headings).toEqual([2, 4].map((n) => ({ from: state.doc.line(n).from, level: 1 })))
    expect(hidden).toEqual([2, 4].map((n) => ({ from: state.doc.line(n).from, to: state.doc.line(n).from + 2 })))
  })

  it('does not hide escaped wiki markup or wiki-shaped text in inline code or an image', () => {
    const state = editor('\n\\[[Escaped]] `[[Code]]` ![texto](img.png) [literal]')
    expect(inline(state)).toEqual({
      hidden: [state.doc.toString().indexOf('`'), state.doc.toString().lastIndexOf('`')].map((from) => ({ from, to: from + 1 })),
      headings: [], tasks: [], wikiLinks: [],
      rules: [],
    })
  })
})

it('carries section destinations and never double-decorates embeds as wiki links', () => {
  const state = editor('\n[[ Nota # Sección ]] [[#Local]] ![[Nota#Sección]]')
  expect(inline(state).wikiLinks.map(({ title, section }) => [title, section])).toEqual([
    ['Nota', 'Sección'], ['', 'Local'],
  ])
})

describe('live task checkboxes', () => {
  it.each([
    ['- [ ]', { mark: 3, checked: false, text: '' }],
    ['* [X]', { mark: 3, checked: true, text: '' }],
    ['  + [x]\t  tarea  \r\n', { mark: 5, checked: true, text: '  tarea  ' }],
    ['-[ ]', undefined],
    ['- []', undefined],
    ['-  [ ]', undefined],
    ['- [ ]tarea', undefined],
  ])('matches the backend task rule for %j', (line, expected) => {
    expect(parseTaskLine(line)).toEqual(expected)
  })

  it('takes an empty task and a GFM task and changes just the character in the chosen marker', () => {
    const state = editor('activo\n\n- [ ]\n* [X] tarea\n- []')
    expect(syntaxTree(state).toString()).toContain('TaskMarker')
    const { tasks } = inline(state)
    const first = state.doc.line(3).from + 2
    const second = state.doc.line(4).from + 2
    expect(tasks).toEqual([{ from: first, to: first + 3, checked: false }, { from: second, to: second + 3, checked: true }])
    for (const [from, insert] of [[first, 'x'], [second, ' ']] as const) {
      const changes = toggleTaskChange(state, from)
      expect(changes).toEqual({ from: from + 1, to: from + 2, insert })
      expect(state.update({ changes }).newDoc.toString()).toBe(state.sliceDoc(0, from + 1) + insert + state.sliceDoc(from + 2))
    }
    expect(toggleTaskChange(state, first + 1)).toBeUndefined()
  })

  it('never toggles a read-only or fenced marker', () => {
    expect(toggleTaskChange(editor('\n- [ ]', undefined, true), 3)).toBeUndefined()
    expect(toggleTaskChange(editor('\n```\n- [ ]\n```'), 7)).toBeUndefined()
  })
})

describe('live block widgets', () => {
  const code = '```ts\nconst x = 1\n```'
  const table = '| encabezado |\n| --- |\n| celda |'
  const doc = `activo\n\n${code}\n\n${table}\n\nantes ![foto](../attachments/a.png) después`

  it('finds GFM table/fence ranges and places the image after its source line', () => {
    const state = editor(doc)
    expect(syntaxTree(state).toString()).toMatch(/FencedCode.*Table.*Image/)
    expect(collectBlocks(state)).toEqual([
      { from: doc.indexOf(code), to: doc.indexOf(code) + code.length, kind: 'code', source: code },
      { from: doc.indexOf(table), to: doc.indexOf(table) + table.length, kind: 'table', source: table },
      { from: doc.length, to: doc.length, kind: 'image', source: '![foto](../attachments/a.png)' },
    ])
  })

  it('renders standalone embeds as blocks away from the cursor, but not inside code', () => {
    const source = '![[Nota#Sección]]'
    const state = editor(`active\n\n${source}\n\n~~~\n![[Ignored]]\n~~~`)
    expect(collectBlocks(state).map(({ kind, source }) => [kind, source])).toEqual([
      ['embed', source], ['code', '~~~\n![[Ignored]]\n~~~'],
    ])
    expect(collectBlocks(state.update({ selection: { anchor: 8 } }).state).map(({ kind }) => kind)).toEqual(['code'])
  })

  it('shows mixed-line embeds below their source without treating them as Markdown images', () => {
    const state = editor('active\n\nbefore ![[One]] and ![[Two]](url)\n\n`![[Not an embed]]`\n\n![photo](a.png)')
    expect(collectBlocks(state)).toEqual([
      { from: state.doc.line(3).to, to: state.doc.line(3).to, kind: 'embed', source: '![[One]]' },
      { from: state.doc.line(3).to, to: state.doc.line(3).to, kind: 'embed', source: '![[Two]]' },
      { from: state.doc.length, to: state.doc.length, kind: 'image', source: '![photo](a.png)' },
    ])
  })

  it('locates the current table at its exact start and separates container prefixes', () => {
    const nested = '> | A | B |\n> | --- | --- |\n> | [[Note]] | b |'
    const state = editor(`intro\n\n${nested}\n\nafter`)
    const from = state.doc.line(3).from
    expect(tableBlockAt(state, from)).toEqual({
      from, to: from + nested.length, source: '| A | B |\n| --- | --- |\n| [[Note]] | b |',
      firstPrefix: '> ', continuationPrefix: '> ',
    })
    expect(tableBlockAt(state, from + 1)).toBeUndefined()
    const moved = state.update({ changes: { from: 0, insert: 'new ' } }).state
    expect(tableBlockAt(moved, from)).toBeUndefined()
    expect(tableBlockAt(moved, from + 4)?.from).toBe(from + 4)
  })

  it('reveals blocks when touched by any selection, but keeps an image below its raw source', () => {
    const state = editor(doc, EditorSelection.create([
      EditorSelection.cursor(doc.indexOf(code)),
      EditorSelection.range(doc.indexOf('celda'), doc.length),
    ]))
    expect(collectBlocks(state)).toEqual([
      { from: doc.length, to: doc.length, kind: 'image', source: '![foto](../attachments/a.png)' },
    ])
  })
})

describe('horizontal rules and setext headings', () => {
  it('turns a standalone --- into a rule outside the cursor line', () => {
    const state = editor('uno\n\n---\n\ndos', EditorSelection.single(0))
    const { rules, hidden } = inline(state)
    expect(rules).toEqual([{ from: 5 }])
    expect(hidden.map(({ from, to }) => state.sliceDoc(from, to))).toEqual(['---'])
  })

  it('accepts *** and ___ and leaves the rule raw on the cursor line', () => {
    const state = editor('a\n\n***\n\n___', EditorSelection.single(4))
    expect(inline(state).rules).toEqual([{ from: 8 }])
  })

  it('never treats --- inside fenced code as a rule', () => {
    expect(inline(editor('x\n\n```\n---\n```', EditorSelection.single(0))).rules).toEqual([])
  })

  it('sizes a setext heading and hides its underline', () => {
    const state = editor('x\n\nTítulo\n---\n\ny', EditorSelection.single(0))
    const { headings, hidden, rules } = inline(state)
    expect(headings).toEqual([{ from: 3, level: 2 }])
    expect(rules).toEqual([])
    expect(hidden.map(({ from, to }) => state.sliceDoc(from, to))).toEqual(['---'])
  })
})

describe('parseEditorMode', () => {
  it('keeps the reading mode and maps everything else, including the removed source mode, to live', () => {
    expect(parseEditorMode('preview')).toBe('preview')
    expect(parseEditorMode('source')).toBe('live')
    expect(parseEditorMode(null)).toBe('live')
  })
})
