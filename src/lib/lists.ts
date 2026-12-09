import { syntaxTree } from '@codemirror/language'
import type { ChangeSpec, EditorState, Line, TransactionSpec } from '@codemirror/state'

type Item = { indent: number; content: number; number?: { from: number; to: number; value: number } }

const itemPattern = /^([ ]*)(?:[-*+]|(\d{1,9})[.)])(?:([ ]+)|$)/u
const codeNodes = new Set(['FencedCode', 'CodeBlock'])

function indentOf(text: string) {
  return /^[ ]*/u.exec(text)![0].length
}

function inCode(state: EditorState, pos: number) {
  for (let node = syntaxTree(state).resolveInner(pos, 1); node; node = node.parent!) {
    if (codeNodes.has(node.name)) return true
    if (!node.parent) break
  }
  return false
}

function parseItem(state: EditorState, line: Line): Item | undefined {
  const match = itemPattern.exec(line.text)
  if (!match || inCode(state, line.from)) return
  const indent = match[1].length
  const markerEnd = match[0].length - (match[3]?.length ?? 0)
  const item: Item = { indent, content: markerEnd + (match[3] ? match[3].length : 1) }
  if (match[2]) item.number = { from: line.from + indent, to: line.from + indent + match[2].length, value: Number(match[2]) }
  return item
}

/** The item's own line plus its nested lines, without trailing blank lines. */
function blockEnd(state: EditorState, start: number, indent: number) {
  let end = start
  for (let n = start + 1; n <= state.doc.lines; n++) {
    const text = state.doc.line(n).text
    if (!text.trim()) continue
    if (indentOf(text) <= indent) break
    end = n
  }
  return end
}

/** The closest earlier item at `indent`, skipping deeper lines, before anything shallower. */
function previousAt(state: EditorState, start: number, indent: number) {
  for (let n = start - 1; n >= 1; n--) {
    const line = state.doc.line(n)
    if (!line.text.trim()) continue
    const lineIndent = indentOf(line.text)
    if (lineIndent > indent) continue
    if (lineIndent < indent) return
    const item = parseItem(state, line)
    return item && { line: n, item }
  }
}

/** The closest earlier item that is shallower than `indent`. */
function parentOf(state: EditorState, start: number, indent: number) {
  for (let n = start - 1; n >= 1; n--) {
    const line = state.doc.line(n)
    if (!line.text.trim() || indentOf(line.text) >= indent) continue
    const item = parseItem(state, line)
    return item && { line: n, item }
  }
}

function selectedItems(state: EditorState) {
  const lines = new Set<number>()
  for (const range of state.selection.ranges) {
    const last = state.doc.lineAt(range.to).number
    for (let n = state.doc.lineAt(range.from).number; n <= last; n++) lines.add(n)
  }
  return [...lines].sort((a, b) => a - b)
    .map((n) => ({ line: n, item: parseItem(state, state.doc.line(n)) }))
    .filter((entry): entry is { line: number; item: Item } => entry.item !== undefined)
}

function shift(state: EditorState, item: { line: number; item: Item }, target: number, number: number | undefined) {
  const changes: ChangeSpec[] = []
  const delta = target - item.item.indent
  for (let n = item.line; n <= blockEnd(state, item.line, item.item.indent); n++) {
    const line = state.doc.line(n)
    if (!line.text.trim()) continue
    if (delta > 0) changes.push({ from: line.from, insert: ' '.repeat(delta) })
    else changes.push({ from: line.from, to: line.from + Math.min(-delta, indentOf(line.text)) })
  }
  if (item.item.number && number !== undefined && number !== item.item.number.value) {
    changes.push({ ...item.item.number, insert: String(number) })
  }
  return changes
}

function nextNumber(previous: { item: Item } | undefined) {
  return previous?.item.number ? previous.item.number.value + 1 : 1
}

/**
 * Tab in a list: nest each selected item (with its children) under the previous
 * sibling, aligned to that sibling's text. Returns null outside lists so the key
 * keeps its default meaning, and an empty spec when nothing can move.
 */
export function indentListItems(state: EditorState): TransactionSpec | null {
  return moveItems(state, (entry) => {
    const sibling = previousAt(state, entry.line, entry.item.indent)
    if (!sibling) return
    const target = sibling.item.indent + sibling.item.content
    return shift(state, entry, target, nextNumber(previousAt(state, entry.line, target)))
  })
}

/** Shift+Tab in a list: move each selected item (with its children) up one level. */
export function outdentListItems(state: EditorState): TransactionSpec | null {
  return moveItems(state, (entry) => {
    if (entry.item.indent === 0) return
    const target = parentOf(state, entry.line, entry.item.indent)?.item.indent ?? 0
    return shift(state, entry, target, nextNumber(previousAt(state, entry.line, target)))
  })
}

function moveItems(state: EditorState, move: (entry: { line: number; item: Item }) => ChangeSpec[] | undefined) {
  if (state.readOnly) return null
  const items = selectedItems(state)
  if (!items.length) return null
  const changes: ChangeSpec[] = []
  let covered = 0
  for (const entry of items) {
    // A selected item nested in an already moved one travels with its parent.
    if (entry.line <= covered) continue
    covered = blockEnd(state, entry.line, entry.item.indent)
    changes.push(...(move(entry) ?? []))
  }
  return changes.length ? { changes, userEvent: 'input.indent' } : {}
}
