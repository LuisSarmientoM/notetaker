import { isolateHistory } from '@codemirror/commands'
import { EditorSelection } from '@codemirror/state'
import type { ChangeSpec, EditorState, TransactionSpec } from '@codemirror/state'

const inlineMarkers = {
  bold: [['**', '**'], ['__', '__']],
  italic: [['*', '*'], ['_', '_']],
  strike: [['~~', '~~']],
  code: [['`', '`']],
  link: [['[[', ']]']],
} as const

const lineMarkers = { h1: '# ', h2: '## ', h3: '### ', list: '- ', task: '- [ ] ' } as const
const linePrefix = /^(?:(#{1,6})(?=[\t ]|$)|(?:[-+*]|\d{1,9}[.)])(?=[\t ]|$)(?:[\t ]+(\[[ xX]\])(?=[\t ]|$))?)[\t ]*/

export type InlineFormat = keyof typeof inlineMarkers
export type LineFormat = keyof typeof lineMarkers

const formatHistory = isolateHistory.of('full')

export function toggleInline(state: EditorState, kind: InlineFormat): TransactionSpec {
  if (state.readOnly) return {}
  const markers = inlineMarkers[kind]
  // Paired delimiter edits leave the enclosed text untouched, including its selection.
  const edit = state.changeByRange((range) => {
    const at = (pos: number) => state.sliceDoc(pos, pos + 1)
    const target = (range.empty && state.wordAt(range.head)) || range
    const { from, to } = target

    const remove = (left: number, right: number, open: string, close: string) => {
      const changes = [{ from: left, to: left + open.length }, { from: right, to: right + close.length }]
      const mapped = range.map(state.changes(changes))
      return { changes, range: mapped }
    }

    const wrapped = (left: number, right: number, open: string, close: string, includesMarkers = false) => {
      if (left < 0 || state.sliceDoc(left, left + open.length) !== open ||
        state.sliceDoc(right, right + close.length) !== close) return false
      // A single * or _ in a double run belongs to bold, not italic. In a
      // triple run it can be removed while leaving bold in place.
      if (kind !== 'italic') return true
      const count = (start: number, step: number) => {
        let size = 0
        while (start >= 0 && start < state.doc.length && at(start) === open) {
          size += 1
          start += step
        }
        return size
      }
      const direction = includesMarkers ? 1 : -1
      return count(left, direction) % 2 === 1 && count(right, -direction) % 2 === 1
    }

    for (const [open, close] of markers) {
      if (!range.empty && to - from >= open.length + close.length && wrapped(from, to - close.length, open, close, true)) {
        return remove(from, to - close.length, open, close)
      }
      if (wrapped(from - open.length, to, open, close)) return remove(from - open.length, to, open, close)
    }

    const [open, close] = markers[0]
    const changes: ChangeSpec = from === to ? { from, insert: open + close }
      : [{ from, insert: open }, { from: to, insert: close }]
    return { changes, range: EditorSelection.range(range.anchor + open.length, range.head + open.length) }
  })
  return { ...edit, annotations: formatHistory, userEvent: 'input.format' }
}

export function toggleLine(state: EditorState, kind: LineFormat): TransactionSpec {
  if (state.readOnly) return {}
  const targets = new Set<number>()
  for (const { from, to } of state.selection.ranges) {
    const first = state.doc.lineAt(from)
    // A nonempty selection ending at the next line's start does not include that line.
    const last = state.doc.lineAt(to > from ? to - 1 : to)
    for (let n = first.number; n <= last.number; n += 1) targets.add(n)
  }
  const changes = state.changes([...targets].map((n) => {
    const line = state.doc.line(n)
    const indent = /^[\t ]*/.exec(line.text)![0].length
    const prefix = linePrefix.exec(line.text.slice(indent))
    const same = prefix?.[1] ? prefix[1] === lineMarkers[kind].trimEnd()
      : prefix && (prefix[2] ? kind === 'task' : kind === 'list')
    const from = line.from + indent
    const to = from + (prefix?.[0].length ?? 0)
    return { from, to, insert: same ? '' : lineMarkers[kind] }
  }))
  const selection = EditorSelection.create(state.selection.ranges.map((range) => {
    if (range.empty) return EditorSelection.cursor(changes.mapPos(range.head, 1))
    const from = changes.mapPos(range.from, -1)
    const to = changes.mapPos(range.to, 1)
    return range.anchor === range.from ? EditorSelection.range(from, to) : EditorSelection.range(to, from)
  }), state.selection.mainIndex)
  return { changes, selection, annotations: formatHistory, userEvent: 'input.format' }
}
