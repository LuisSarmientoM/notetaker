<script lang="ts">
  import { onMount } from 'svelte'
  import { get } from 'svelte/store'
  import { minimalSetup } from 'codemirror'
  import { acceptCompletion, autocompletion, completionKeymap, insertCompletionText, pickedCompletion } from '@codemirror/autocomplete'
  import type { Completion, CompletionSource } from '@codemirror/autocomplete'
  import { markdown } from '@codemirror/lang-markdown'
  import { HighlightStyle, syntaxHighlighting, syntaxTree } from '@codemirror/language'
  import { Annotation, Compartment, EditorState, Prec, Transaction } from '@codemirror/state'
  import type { SelectionRange } from '@codemirror/state'
  import { Decoration, EditorView, keymap, MatchDecorator, ViewPlugin } from '@codemirror/view'
  import type { ViewUpdate } from '@codemirror/view'
  import { api } from '../lib/api'
  import { extensionFor, relativeAttachmentPath } from '../lib/attachments'
  import { completionTrigger, linkApply, rankCompletions } from '../lib/completion'
  import { inlineMarks, startsTag } from '../lib/markdown'
  import { notes, tags, titleKey } from '../lib/stores'

  let { content, titles, noteFolder, locked, focusLine = null, onFocusedLine, onEdit, onError }: {
    content: string
    titles: ReadonlySet<string>
    noteFolder: string
    locked: boolean
    focusLine?: { line: number; nonce: number } | null
    onFocusedLine?: (nonce: number) => void
    onEdit: (content: string) => void
    onError: (error: unknown) => void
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
  const pendingPastes = new Set<{ range: SelectionRange }>()

  function pasteImages(event: ClipboardEvent, editor: EditorView) {
    const clipboard = event.clipboardData
    if (!clipboard || locked || editor.state.readOnly) return false
    const images = Array.from(clipboard.items)
      .filter((item) => item.kind === 'file' && item.type.startsWith('image/'))
      .map((item) => item.getAsFile())
      .filter((file): file is File => file !== null)
    if (!images.length) images.push(...Array.from(clipboard.files).filter((file) => file.type.startsWith('image/')))
    if (!images.length) return false

    event.preventDefault()
    void insertImages(editor, images).catch(onError)
    return true
  }

  async function insertImages(editor: EditorView, images: File[]) {
    const paste = { range: editor.state.selection.main }
    pendingPastes.add(paste)
    const paths: string[] = []
    try {
      for (const image of images) {
        if (!pendingPastes.has(paste) || locked) break
        const ext = extensionFor(image.type)
        if (!ext) {
          onError(`Formato de imagen no admitido: ${image.type}`)
          continue
        }
        try {
          paths.push(await api.saveAttachment(new Uint8Array(await image.arrayBuffer()), ext))
        } catch (problem) {
          onError(problem)
        }
      }
    } finally {
      const current = pendingPastes.delete(paste)
      if (paths.length) {
        if (!current || locked || editor.state.readOnly) {
          onError('La nota cambió antes de insertar la imagen.')
        } else {
          const { from, to } = paste.range
          const insert = paths.map((path) => `![](${relativeAttachmentPath(noteFolder, path)})`).join('\n')
          editor.dispatch({ changes: { from, to, insert }, selection: { anchor: from + insert.length }, userEvent: 'input.paste' })
        }
      }
    }
  }

  function inCode(state: EditorState, pos: number, side: 0 | 1 = 1) {
    for (let node = syntaxTree(state).resolveInner(pos, side); node; ) {
      if (codeNodes.has(node.name)) return true
      if (!node.parent) break
      node = node.parent
    }
    return false
  }

  const source: CompletionSource = ({ state, pos }) => {
    if (state.readOnly || inCode(state, pos, 0)) return null
    const line = state.doc.lineAt(pos)
    const trigger = completionTrigger(line.text, pos - line.from)
    if (!trigger) return null

    const from = line.from + trigger.from
    if (inCode(state, from - (trigger.kind === 'link' ? 2 : 1))) return null

    const options = trigger.kind === 'link'
      ? rankCompletions(get(notes), trigger.query, ({ title }) => title).map(({ title, folder }) => ({
          label: title,
          detail: folder,
          apply(editor: EditorView, completion: Completion, from: number, to: number) {
            const insert = linkApply(title, editor.state.sliceDoc(to, to + 2))
            editor.dispatch({
              ...insertCompletionText(editor.state, insert, from, to),
              annotations: pickedCompletion.of(completion),
            })
          },
        }))
      : rankCompletions(get(tags), trigger.query, ({ tag }) => tag, ({ count }) => count).map(({ tag, count }) => ({
          label: tag,
          detail: String(count),
        }))
    return options.length ? { from, options, filter: false } : null
  }

  function noteMarks(knownTitles: ReadonlySet<string>) {
    const matcher = new MatchDecorator({
      regexp: inlineMarks(),
      decorate(add, from, to, match, editor) {
        if (inCode(editor.state, from)) return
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
    '& .cm-tooltip.cm-tooltip-autocomplete': {
      color: 'var(--text)', backgroundColor: 'var(--bg-sidebar)', border: '1px solid var(--border)',
    },
    '& .cm-tooltip-autocomplete ul li[aria-selected]': { backgroundColor: 'var(--bg-active)', color: 'var(--text)' },
    '.cm-completionDetail': { color: 'var(--text-muted)' },
  }, { dark: true })

  onMount(() => {
    const editor = new EditorView({
      doc: content,
      parent: host,
      extensions: [
        minimalSetup,
        markdown(),
        autocompletion({ override: [source], activateOnTyping: true, defaultKeymap: false }),
        Prec.highest(keymap.of([...completionKeymap, { key: 'Tab', run: acceptCompletion }])),
        syntaxHighlighting(HighlightStyle.define([])),
        theme,
        EditorView.lineWrapping,
        EditorView.contentAttributes.of({ 'aria-label': 'Contenido de la nota' }),
        marks.of(noteMarks(titles)),
        editable.of([EditorState.readOnly.of(locked), EditorView.editable.of(!locked)]),
        Prec.highest(EditorView.domEventHandlers({ paste: pasteImages })),
        EditorView.updateListener.of((update) => {
          if (!update.docChanged) return
          if (update.transactions.some((transaction) => transaction.annotation(external))) {
            pendingPastes.clear()
          } else {
            // Keep the original paste position as the user continues editing.
            for (const paste of pendingPastes) paste.range = paste.range.map(update.changes, 1)
            onEdit(update.state.doc.toString())
          }
        }),
      ],
    })
    view = editor
    return () => {
      pendingPastes.clear()
      editor.destroy()
    }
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

  $effect(() => {
    const request = focusLine
    if (!view || !request) return
    const line = Math.min(Math.max(1, request.line), view.state.doc.lines)
    view.dispatch({ selection: { anchor: view.state.doc.line(line).from }, scrollIntoView: true })
    view.focus()
    onFocusedLine?.(request.nonce)
  })
</script>

<div bind:this={host}></div>
