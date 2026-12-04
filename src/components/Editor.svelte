<script lang="ts">
  import { onMount } from 'svelte'
  import { minimalSetup } from 'codemirror'
  import { markdown } from '@codemirror/lang-markdown'
  import { HighlightStyle, syntaxHighlighting, syntaxTree } from '@codemirror/language'
  import { Annotation, Compartment, EditorState, Transaction } from '@codemirror/state'
  import { Decoration, EditorView, MatchDecorator, ViewPlugin } from '@codemirror/view'
  import type { ViewUpdate } from '@codemirror/view'
  import { inlineMarks, startsTag } from '../lib/markdown'
  import { titleKey } from '../lib/stores'

  let { content, titles, locked, onEdit }: {
    content: string
    titles: ReadonlySet<string>
    locked: boolean
    onEdit: (content: string) => void
  } = $props()

  let host: HTMLDivElement
  let view = $state.raw<EditorView>()
  const external = Annotation.define<boolean>()
  const marks = new Compartment()
  const editable = new Compartment()
  const codeNodes = new Set(['FencedCode', 'CodeBlock', 'InlineCode'])
  const wiki = Decoration.mark({ class: 'cm-note-link' })
  const broken = Decoration.mark({ class: 'cm-note-link-broken' })
  const tag = Decoration.mark({ class: 'cm-note-tag' })

  function noteMarks(knownTitles: ReadonlySet<string>) {
    const matcher = new MatchDecorator({
      regexp: inlineMarks(),
      decorate(add, from, to, match, editor) {
        for (let node = syntaxTree(editor.state).resolveInner(from, 1); node; ) {
          if (codeNodes.has(node.name)) return
          if (!node.parent) break
          node = node.parent
        }
        if (match[1] !== undefined) {
          const title = match[1].trim()
          if (title) add(from, to, knownTitles.has(titleKey(title)) ? wiki : broken)
        } else {
          const line = editor.state.doc.lineAt(from)
          if (startsTag(line.text, from - line.from)) add(from, to, tag)
        }
      },
    })
    return ViewPlugin.fromClass(class {
      decorations
      constructor(editor: EditorView) { this.decorations = matcher.createDeco(editor) }
      update(update: ViewUpdate) {
        this.decorations = syntaxTree(update.startState) !== syntaxTree(update.state)
          ? matcher.createDeco(update.view)
          : matcher.updateDeco(update, this.decorations)
      }
    }, { decorations: (plugin) => plugin.decorations })
  }

  const theme = EditorView.theme({
    '&': { color: 'var(--text)', backgroundColor: 'var(--bg)' },
    '&.cm-focused': { outline: 'none' },
    '.cm-content': { fontFamily: 'ui-monospace, SFMono-Regular, Consolas, monospace', caretColor: 'var(--text)', padding: '0.15rem 0' },
    '.cm-line': { padding: '0', lineHeight: '1.65' },
    '.cm-cursor, .cm-dropCursor': { borderLeftColor: 'var(--text)' },
    '& .cm-selectionBackground, &.cm-focused .cm-selectionBackground': { backgroundColor: 'var(--bg-input)' },
    '.cm-content ::selection': { backgroundColor: 'var(--bg-input)' },
    '.cm-specialChar': { color: 'var(--text-muted)' },
    '.cm-note-link': { color: 'var(--link)' },
    '.cm-note-link-broken': { color: 'var(--link-broken)' },
    '.cm-note-tag': { color: 'var(--text-muted)' },
  }, { dark: true })

  onMount(() => {
    const editor = new EditorView({
      doc: content,
      parent: host,
      extensions: [
        minimalSetup,
        markdown(),
        syntaxHighlighting(HighlightStyle.define([])),
        theme,
        EditorView.lineWrapping,
        EditorView.contentAttributes.of({ 'aria-label': 'Contenido de la nota' }),
        marks.of(noteMarks(titles)),
        editable.of([EditorState.readOnly.of(locked), EditorView.editable.of(!locked)]),
        EditorView.updateListener.of((update) => {
          if (update.docChanged && !update.transactions.some((transaction) => transaction.annotation(external))) {
            onEdit(update.state.doc.toString())
          }
        }),
      ],
    })
    view = editor
    return () => editor.destroy()
  })

  $effect(() => view?.dispatch({ effects: marks.reconfigure(noteMarks(titles)) }))
  $effect(() => view?.dispatch({ effects: editable.reconfigure([EditorState.readOnly.of(locked), EditorView.editable.of(!locked)]) }))
  $effect(() => {
    const incoming = content
    if (view && incoming !== view.state.doc.toString()) {
      view.dispatch({
        changes: { from: 0, to: view.state.doc.length, insert: incoming },
        annotations: [external.of(true), Transaction.addToHistory.of(false)],
      })
    }
  })
</script>

<div bind:this={host}></div>
