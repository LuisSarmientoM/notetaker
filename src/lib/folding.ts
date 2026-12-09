import { codeFolding, foldable, foldGutter, foldKeymap } from '@codemirror/language'
import type { EditorState, Extension } from '@codemirror/state'
import { keymap } from '@codemirror/view'

/**
 * The Markdown language already knows how to fold a heading's section (up to the
 * next heading of the same or higher level) and a list item with its nested
 * items. This turns those ranges into a gutter, a placeholder and shortcuts.
 */
export function noteFolding(): Extension {
  return [
    codeFolding({
      placeholderDOM(view, onclick) {
        const element = view.dom.ownerDocument.createElement('span')
        element.className = 'cm-note-fold'
        element.textContent = '…'
        element.title = 'Desplegar'
        element.setAttribute('aria-label', 'Desplegar')
        element.onclick = onclick
        return element
      },
    }),
    foldGutter({
      markerDOM(open) {
        const element = document.createElement('span')
        element.className = open ? 'cm-note-fold-marker' : 'cm-note-fold-marker cm-note-fold-closed'
        element.textContent = open ? '▾' : '▸'
        element.title = open ? 'Plegar' : 'Desplegar'
        return element
      },
    }),
    keymap.of(foldKeymap),
  ]
}

/** The range a fold of 1-based `line` would hide, or null when it can't fold. */
export function foldRangeAtLine(state: EditorState, line: number) {
  if (line < 1 || line > state.doc.lines) return null
  const { from, to } = state.doc.line(line)
  return foldable(state, from, to)
}
