import { syntaxTree } from '@codemirror/language'
import type { EditorState } from '@codemirror/state'
import { inlineMarks, parseNoteTarget } from './markdown'
import type { NoteTarget } from './embeds'

type Span = { from: number; to: number }
type Task = Span & { checked: boolean }
type WikiLink = Span & NoteTarget
type Block = Span & { kind: 'code' | 'table' | 'image' | 'embed'; source: string }

export type EditorMode = 'live' | 'preview'

/** The removed `source` mode, like any unknown value, falls back to live. */
export function parseEditorMode(value: string | null): EditorMode {
  return value === 'preview' ? 'preview' : 'live'
}

function touchesSelection(state: EditorState, from: number, to: number) {
  return state.selection.ranges.some((range) => from <= range.to && to >= range.from)
}

function inside(state: EditorState, pos: number, names: ReadonlySet<string>) {
  for (let node = syntaxTree(state).resolve(pos, 1); node; ) {
    if (names.has(node.name)) return true
    if (!node.parent) break
    node = node.parent
  }
  return false
}

const fence = new Set(['FencedCode'])
const wikiExcluded = new Set(['FencedCode', 'CodeBlock', 'InlineCode', 'Image', 'Escape'])
const taskLine = /^(\p{White_Space}*[-*+] \[)([ xX])\](?:[ \t]([^\n]*))?$/u

// Match tasks.rs, including body text after exactly one separator and empty tasks
// (which are not always covered by the GFM TaskMarker node).
export function parseTaskLine(source: string) {
  const match = taskLine.exec(source.replace(/\r?\n$|\r$/u, ''))
  if (match) return { mark: match[1].length, checked: match[2] !== ' ', text: match[3] ?? '' }
}

function taskAtLine(state: EditorState, line: ReturnType<EditorState['doc']['lineAt']>): Task | undefined {
  const task = parseTaskLine(line.text)
  if (!task) return
  const from = line.from + task.mark - 1
  if (from < syntaxTree(state).length && !inside(state, from, fence)) {
    return { from, to: from + 3, checked: task.checked }
  }
}

export function toggleTaskChange(state: EditorState, from: number) {
  if (state.readOnly || from < 0 || from > state.doc.length) return
  const task = taskAtLine(state, state.doc.lineAt(from))
  if (task?.from === from) return { from: from + 1, to: from + 2, insert: task.checked ? ' ' : 'x' }
}

export function collectInline(state: EditorState, visible: readonly Span[]) {
  const hidden = new Map<number, number>()
  const headings = new Map<number, number>()
  const tasks = new Map<number, Task>()
  const wikiLinks = new Map<number, WikiLink>()
  const rules = new Set<number>()
  const tree = syntaxTree(state)

  for (const range of visible) {
    // Inline replacements must never cross line breaks. Don't show decorations
    // on any line intersecting a selection, including secondary selections.
    function hide(from: number, to: number) {
      const end = Math.min(to, range.to)
      for (let pos = Math.max(from, range.from); pos < end;) {
        const line = state.doc.lineAt(pos)
        const stop = Math.min(end, line.to)
        if (pos < stop && !touchesSelection(state, line.from, line.to)) {
          hidden.set(pos, Math.max(stop, hidden.get(pos) ?? pos))
        }
        pos = line.to + 1
      }
    }

    tree.iterate({ ...range, enter(node) {
      const { name, from, to } = node
      if (name === 'FencedCode' || name === 'CodeBlock' || name === 'Image') return false
      const level = /^ATXHeading([1-6])$/u.exec(name)
      if (level) {
        const line = state.doc.lineAt(from)
        if (!touchesSelection(state, line.from, line.to)) headings.set(line.from, Number(level[1]))
        const marks = node.node.getChildren('HeaderMark')
        if (marks.length) {
          // Leave additional leading or trailing text intact; the opening mark
          // consumes the space separating it from the title.
          const opening = marks[0]
          const after = /^[ \t]*/u.exec(state.sliceDoc(opening.to, line.to))?.[0].length ?? 0
          hide(opening.from, opening.to + after)
          if (marks[1]) hide(marks[1].from, marks[1].to)
        }
      } else if (name === 'HorizontalRule') {
        const line = state.doc.lineAt(from)
        if (!touchesSelection(state, line.from, line.to)) rules.add(line.from)
        hide(from, to)
      } else if (name === 'SetextHeading1' || name === 'SetextHeading2') {
        // `Text\n---` is a level-2 heading in Markdown, not a rule.
        if (!touchesSelection(state, from, to)) headings.set(state.doc.lineAt(from).from, name === 'SetextHeading1' ? 1 : 2)
        const underline = node.node.getChild('HeaderMark')
        if (underline) hide(underline.from, underline.to)
      } else if (name === 'EmphasisMark' || name === 'CodeMark') {
        hide(from, to)
      } else if (name === 'Link') {
        const [opening, closing, destination] = node.node.getChildren('LinkMark')
        if (destination && state.sliceDoc(destination.from, destination.to) === '(') {
          hide(opening.from, opening.to)
          hide(closing.from, to)
        }
      }
    } })

    const lastLine = state.doc.lineAt(range.to).number
    for (let n = state.doc.lineAt(range.from).number; n <= lastLine; n++) {
      const line = state.doc.line(n)
      if (line.from >= tree.length) break
      if (!touchesSelection(state, line.from, line.to)) {
        const task = taskAtLine(state, line)
        if (task && task.from < range.to && task.to > range.from) tasks.set(task.from, task)
      }
      for (const match of line.text.matchAll(inlineMarks())) {
        const target = match[1] && !match[0].startsWith('!') ? parseNoteTarget(match[1]) : undefined
        if (!target) continue
        const from = line.from + match.index
        const to = from + match[0].length
        if (to <= range.from || from >= range.to || inside(state, from, wikiExcluded)) continue
        wikiLinks.set(from, { from, to, ...target })
        hide(from, from + 2)
        hide(to - 2, to)
      }
    }
  }

  return {
    hidden: [...hidden].sort(([a], [b]) => a - b).map(([from, to]) => ({ from, to })),
    headings: [...headings].map(([from, level]) => ({ from, level })),
    tasks: [...tasks.values()],
    wikiLinks: [...wikiLinks.values()],
    rules: [...rules].sort((a, b) => a - b).map((from) => ({ from })),
  }
}

function blockRange(state: EditorState, node: Span): Span {
  return { from: state.doc.lineAt(node.from).from, to: state.doc.lineAt(node.to).to }
}

export function tableBlockAt(state: EditorState, from: number) {
  const line = state.doc.lineAt(from)
  if (from !== line.from) return
  for (let node = syntaxTree(state).resolve(line.to, -1); node; ) {
    if (node.name === 'Table') {
      const range = blockRange(state, node)
      if (range.from !== from) return
      const header = node.getChild('TableHeader')
      const delimiter = node.getChild('TableDelimiter')
      if (!header || !delimiter) return
      const rows = [header, delimiter, ...node.getChildren('TableRow')]
      // Strip Markdown container prefixes for editing and restore them when writing.
      return {
        ...range,
        source: rows.map((row) => state.sliceDoc(row.from, state.doc.lineAt(row.from).to)).join('\n'),
        firstPrefix: state.sliceDoc(from, header.from),
        continuationPrefix: state.sliceDoc(state.doc.lineAt(delimiter.from).from, delimiter.from),
      }
    }
    if (!node.parent) break
    node = node.parent
  }
}

export function collectBlocks(state: EditorState): Block[] {
  const blocks: Block[] = []
  syntaxTree(state).iterate({ enter(node) {
    if (node.name === 'FencedCode' || node.name === 'Table') {
      const { from, to } = blockRange(state, node)
      if (!touchesSelection(state, from, to)) {
        blocks.push({
          from, to, kind: node.name === 'Table' ? 'table' : 'code', source: state.sliceDoc(from, to),
        })
        return false
      }
    } else if (node.name === 'Image') {
      // Lezer sees the nested brackets as an image label, even without a URL.
      const match = inlineMarks().exec(state.sliceDoc(node.from, node.to))
      if (match?.index === 0 && match[0].startsWith('!') && match[1] && parseNoteTarget(match[1])) {
        const { from, to, text } = state.doc.lineAt(node.from)
        if (!touchesSelection(state, from, to)) {
          blocks.push({ from: text.trim() === match[0] ? from : to, to, kind: 'embed', source: match[0] })
        }
        return false
      }
      // Only inline images can be rendered in isolation from the rest of the note.
      const [, , destination] = node.node.getChildren('LinkMark')
      if (destination && state.sliceDoc(destination.from, destination.to) === '(') {
        const end = state.doc.lineAt(node.to).to
        blocks.push({ from: end, to: end, kind: 'image', source: state.sliceDoc(node.from, node.to) })
      }
      return false
    }
  } })
  return blocks
}
