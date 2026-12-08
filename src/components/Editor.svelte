<script lang="ts">
  import { onMount } from 'svelte'
  import { get } from 'svelte/store'
  import { minimalSetup } from 'codemirror'
  import { acceptCompletion, autocompletion, completionKeymap, insertCompletionText, pickedCompletion } from '@codemirror/autocomplete'
  import type { Completion, CompletionSource } from '@codemirror/autocomplete'
  import { isolateHistory } from '@codemirror/commands'
  import { markdown, markdownLanguage } from '@codemirror/lang-markdown'
  import { HighlightStyle, syntaxHighlighting, syntaxTree } from '@codemirror/language'
  import { classHighlighter, tags as t } from '@lezer/highlight'
  import { Annotation, Compartment, EditorState, Facet, Prec, StateField, Transaction } from '@codemirror/state'
  import type { SelectionRange } from '@codemirror/state'
  import { Decoration, EditorView, keymap, MatchDecorator, ViewPlugin, WidgetType } from '@codemirror/view'
  import type { ViewUpdate } from '@codemirror/view'
  import { api } from '../lib/api'
  import { extensionFor, relativeAttachmentPath } from '../lib/attachments'
  import { completionTrigger, linkApply, rankCompletions } from '../lib/completion'
  import { menuAnchor, opensContextMenu, type MenuEntry, type Point } from '../lib/contextMenu'
  import { toggleInline, toggleLine, type InlineFormat, type LineFormat } from '../lib/format'
  import { findCodeLanguage, highlightVersion } from '../lib/codeHighlight'
  import { noteFolding } from '../lib/folding'
  import { indentListItems, outdentListItems } from '../lib/lists'
  import { collectBlocks, collectInline, toggleTaskChange } from '../lib/livePreview'
  import { inlineMarks, renderNoteMarkdown, startsTag } from '../lib/markdown'
  import { notes, tags, titleKey } from '../lib/stores'
  import ContextMenu from './ContextMenu.svelte'

  let { content, titles, vaultRoot, noteFolder, locked, focusLine = null, onFocusedLine, onNote, onEdit, onError }: {
    content: string
    titles: ReadonlySet<string>
    vaultRoot: string
    noteFolder: string
    locked: boolean
    focusLine?: { line: number; nonce: number } | null
    onFocusedLine?: (nonce: number) => void
    onNote: (title: string) => void
    onEdit: (content: string) => void
    onError: (error: unknown) => void
  } = $props()

  let host: HTMLDivElement
  let view = $state.raw<EditorView>()
  const external = Annotation.define<boolean>()
  const marks = new Compartment()
  const editable = new Compartment()
  const editorMode = new Compartment()
  const codeNodes = new Set(['FencedCode', 'CodeBlock', 'InlineCode'])
  const wiki = Decoration.mark({ class: 'cm-note-link' })
  const broken = Decoration.mark({ class: 'cm-note-link-broken' })
  const tag = Decoration.mark({ class: 'cm-note-tag' })
  const pendingPastes = new Set<{ range: SelectionRange }>()
  let context = $state.raw<{ anchor: Point; editor: EditorView; restoreFocus: () => void } | null>(null)

  function showContext(event: MouseEvent | KeyboardEvent, editor: EditorView) {
    const keyboard = 'key' in event
    if (keyboard && (!opensContextMenu(event) || event.defaultPrevented)) return
    const focused = keyboard && event.target instanceof HTMLElement ? event.target : editor.contentDOM
    const caret = keyboard && focused === editor.contentDOM ? editor.coordsAtPos(editor.state.selection.main.head) : null
    const anchor = menuAnchor(event, focused, caret ? { x: caret.left, y: caret.bottom } : undefined)
    if (!anchor) return
    event.preventDefault()
    if (!keyboard) {
      const pos = editor.posAtCoords(anchor, false)
      const { from, to } = editor.state.selection.main
      if (pos !== null && (pos < from || pos > to)) editor.dispatch({ selection: { anchor: pos } })
    }
    context = {
      anchor,
      editor,
      restoreFocus: () => {
        if (focused === editor.contentDOM || !focused.isConnected) editor.focus()
        else focused.focus({ preventScroll: true })
      },
    }
  }

  function listCommand(editor: EditorView, command: typeof indentListItems) {
    const spec = !locked && command(editor.state)
    if (!spec) return false
    if (spec.changes) editor.dispatch(spec)
    return true
  }

  function canEdit(editor: EditorView) {
    return !locked && !editor.state.readOnly
  }

  async function useClipboard(editor: EditorView, action: 'cut' | 'copy' | 'paste') {
    if (action !== 'copy' && !canEdit(editor)) return
    const { state } = editor
    const { from, to, empty } = state.selection.main
    let text = ''
    try {
      if (action === 'paste') text = await navigator.clipboard.readText()
      else if (!empty) await navigator.clipboard.writeText(state.sliceDoc(from, to))
      else return
    } catch (problem) {
      onError(action === 'paste' ? 'Usa ⌘V para pegar' : problem)
      return
    }
    if (action === 'copy' || !editor.dom.isConnected || !canEdit(editor) || editor.state.doc !== state.doc) return
    const insert = state.toText(text)
    editor.dispatch({
      changes: { from, to, insert }, selection: { anchor: from + insert.length }, scrollIntoView: true,
      annotations: isolateHistory.of('full'), userEvent: action === 'cut' ? 'delete.cut' : 'input.paste',
    })
  }

  function contextEntries(editor: EditorView): MenuEntry[] {
    const noSelection = editor.state.selection.main.empty
    const readOnly = !canEdit(editor)
    const wrap = (label: string, format: InlineFormat) => ({
      label, disabled: readOnly, run: () => { if (canEdit(editor)) editor.dispatch(toggleInline(editor.state, format)) },
    })
    const line = (label: string, format: LineFormat) => ({
      label, disabled: readOnly, run: () => { if (canEdit(editor)) editor.dispatch(toggleLine(editor.state, format)) },
    })
    return [
      { label: 'Cortar', disabled: readOnly || noSelection, run: () => void useClipboard(editor, 'cut') },
      { label: 'Copiar', disabled: noSelection, run: () => void useClipboard(editor, 'copy') },
      { label: 'Pegar', disabled: readOnly, run: () => void useClipboard(editor, 'paste') },
      null,
      wrap('Negrita', 'bold'), wrap('Cursiva', 'italic'), wrap('Tachado', 'strike'), wrap('Código', 'code'),
      null,
      line('Título 1', 'h1'), line('Título 2', 'h2'), line('Título 3', 'h3'),
      line('Lista', 'list'), line('Tarea', 'task'),
      null,
      wrap('Enlace a nota', 'link'),
    ]
  }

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

  class TaskWidget extends WidgetType {
    readonly checked: boolean
    readonly readOnly: boolean
    constructor(checked: boolean, readOnly: boolean) {
      super()
      this.checked = checked
      this.readOnly = readOnly
    }
    eq(other: TaskWidget) { return this.checked === other.checked && this.readOnly === other.readOnly }
    toDOM(view: EditorView) {
      const input = view.dom.ownerDocument.createElement('input')
      input.type = 'checkbox'
      input.className = 'cm-live-task'
      input.checked = this.checked
      input.disabled = this.readOnly
      input.setAttribute('aria-label', 'Marcar tarea')
      input.addEventListener('change', () => {
        const changes = !locked && toggleTaskChange(view.state, view.posAtDOM(input))
        if (changes) {
          view.dispatch({ changes, userEvent: 'input' })
          view.focus()
        } else {
          input.checked = this.checked
        }
      })
      return input
    }
  }

  type Block = ReturnType<typeof collectBlocks>[number]
  type RenderBlock = (source: string) => string
  const blockRenderer = Facet.define<RenderBlock>()

  class BlockWidget extends WidgetType {
    readonly block: Block
    readonly render: RenderBlock
    constructor(block: Block, render: RenderBlock) {
      super()
      this.block = block
      this.render = render
    }
    eq(other: BlockWidget) {
      return this.block.kind === other.block.kind && this.block.source === other.block.source && this.render === other.render
    }
    toDOM(view: EditorView) {
      const element = view.dom.ownerDocument.createElement('div')
      element.className = 'cm-live-block'
      element.innerHTML = this.render(this.block.source)
      for (const image of element.querySelectorAll('img')) {
        image.addEventListener('load', () => view.requestMeasure(), { once: true })
        image.addEventListener('error', () => view.requestMeasure(), { once: true })
      }
      if (this.block.kind !== 'image') {
        const reveal = () => {
          view.dispatch({ selection: { anchor: view.posAtDOM(element) }, scrollIntoView: true })
          view.focus()
        }
        element.tabIndex = 0
        element.title = 'Mostrar código fuente del bloque'
        element.addEventListener('click', (event) => {
          event.preventDefault()
          const title = noteLinkTarget(event, 'a[data-note-title]')
          if (title) onNote(title)
          else reveal()
        })
        element.addEventListener('keydown', (event) => {
          if (event.key === 'Enter' && event.target === element) {
            event.preventDefault()
            reveal()
          }
        })
      }
      return element
    }
  }

  function blockDecorations(state: EditorState) {
    const [render] = state.facet(blockRenderer)
    return Decoration.set(collectBlocks(state).map((block) => {
      const widget = new BlockWidget(block, render)
      return block.kind === 'image'
        ? Decoration.widget({ widget, block: true, side: 1 }).range(block.from)
        : Decoration.replace({ widget, block: true, inclusive: false }).range(block.from, block.to)
    }), true)
  }

  const liveBlocks = StateField.define({
    create: blockDecorations,
    update(previous, transaction) {
      const { startState, state } = transaction
      return transaction.docChanged || !startState.selection.eq(state.selection) ||
        syntaxTree(startState) !== syntaxTree(state) || startState.facet(blockRenderer)[0] !== state.facet(blockRenderer)[0]
        ? blockDecorations(state) : previous
    },
    provide: (field) => EditorView.decorations.from(field),
  })

  const hideMarkup = Decoration.replace({})
  const headingLines = Array.from({ length: 6 }, (_, i) => Decoration.line({ class: `cm-live-h${i + 1}` }))
  const ruleLine = Decoration.line({ class: 'cm-live-hr' })

  function inlineDecorations(view: EditorView) {
    const { hidden, headings, tasks, wikiLinks, rules } = collectInline(view.state, view.visibleRanges)
    return Decoration.set([
      ...hidden.map(({ from, to }) => hideMarkup.range(from, to)),
      ...headings.map(({ from, level }) => headingLines[level - 1].range(from)),
      ...rules.map(({ from }) => ruleLine.range(from)),
      ...tasks.map(({ from, to, checked }) => Decoration.replace({ widget: new TaskWidget(checked, view.state.readOnly) }).range(from, to)),
      ...wikiLinks.map(({ from, to, title }) => Decoration.mark({ class: 'cm-live-wiki', attributes: { 'data-note-title': title } }).range(from, to)),
    ], true)
  }

  const liveInline = ViewPlugin.fromClass(class {
    decorations
    constructor(view: EditorView) { this.decorations = inlineDecorations(view) }
    update(update: ViewUpdate) {
      if (update.docChanged || update.selectionSet || update.viewportChanged ||
        update.startState.readOnly !== update.state.readOnly || syntaxTree(update.startState) !== syntaxTree(update.state)) {
        this.decorations = inlineDecorations(update.view)
      }
    }
  }, { decorations: (plugin) => plugin.decorations })

  function noteLinkTarget(event: MouseEvent, selector: string) {
    if (event.button !== 0 || !(event.metaKey || event.ctrlKey) || !(event.target instanceof Element)) return
    return event.target.closest<HTMLElement>(selector)?.dataset.noteTitle
  }

  const liveLinkEvents = EditorView.domEventHandlers({
    mousedown: (event) => Boolean(noteLinkTarget(event, '.cm-live-wiki')),
    click(event) {
      const title = noteLinkTarget(event, '.cm-live-wiki')
      if (!title) return false
      onNote(title)
      return true
    },
  })
  const liveMarkdown = markdown({ base: markdownLanguage, codeLanguages: findCodeLanguage })
  function liveExtensions(known: ReadonlySet<string>, root: string, folder: string, _grammars: number) {
    return [liveMarkdown, blockRenderer.of((source) => renderNoteMarkdown(source, known, root, folder)), liveBlocks, liveInline, liveLinkEvents]
  }
  // A new renderer (after a code grammar loads) redraws the rendered blocks.
  const modeExtensions = $derived(liveExtensions(titles, vaultRoot, noteFolder, $highlightVersion))

  const noteHighlight = HighlightStyle.define([
    { tag: t.heading1, color: 'var(--note-h1)' },
    { tag: t.heading2, color: 'var(--note-h2)' },
    { tag: [t.heading3, t.heading4, t.heading5, t.heading6], color: 'var(--note-h3)' },
    { tag: t.strong, color: 'var(--note-strong)', fontWeight: '700' },
    { tag: t.emphasis, color: 'var(--note-em)', fontStyle: 'italic' },
    { tag: t.strikethrough, textDecoration: 'line-through' },
    { tag: t.monospace, color: 'var(--note-code)' },
    { tag: t.quote, color: 'var(--note-quote)' },
  ])

  const theme = EditorView.theme({
    '&': { color: 'var(--note-text)', backgroundColor: 'var(--bg)' },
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
    // The hidden `---` leaves an empty line; draw the rule through its middle.
    '.cm-line.cm-live-hr': { backgroundImage: 'linear-gradient(var(--border), var(--border))', backgroundSize: '100% 1px', backgroundRepeat: 'no-repeat', backgroundPosition: 'center' },
    '& .cm-tooltip.cm-tooltip-autocomplete': {
      color: 'var(--text)', backgroundColor: 'var(--bg-sidebar)', border: '1px solid var(--border)',
    },
    '& .cm-tooltip-autocomplete ul li[aria-selected]': { backgroundColor: 'var(--bg-active)', color: 'var(--text)' },
    '.cm-completionDetail': { color: 'var(--text-muted)' },
    '.cm-gutters': { backgroundColor: 'var(--bg)', border: 'none', color: 'var(--text-muted)' },
    '.cm-foldGutter .cm-gutterElement': { padding: '0 0.3rem 0 0', cursor: 'pointer', opacity: '0', transition: 'opacity 120ms' },
    '&:hover .cm-foldGutter .cm-gutterElement, .cm-foldGutter .cm-gutterElement:has(.cm-note-fold-closed)': { opacity: '1' },
    '.cm-note-fold-marker:hover': { color: 'var(--text)' },
    '.cm-note-fold': {
      margin: '0 0.3rem', padding: '0 0.35rem', borderRadius: '4px', cursor: 'pointer',
      color: 'var(--text-muted)', backgroundColor: 'var(--bg-input)', border: '1px solid var(--border)',
    },
  }, { dark: true })

  onMount(() => {
    const editor = new EditorView({
      doc: content,
      parent: host,
      extensions: [
        minimalSetup,
        editorMode.of(modeExtensions),
        noteFolding(),
        autocompletion({ override: [source], activateOnTyping: true, defaultKeymap: false }),
        Prec.highest(keymap.of([
          ...completionKeymap,
          { key: 'Tab', run: acceptCompletion },
          { key: 'Tab', run: (editor) => listCommand(editor, indentListItems) },
          { key: 'Shift-Tab', run: (editor) => listCommand(editor, outdentListItems) },
        ])),
        syntaxHighlighting(noteHighlight),
        // tok-* classes color code tokens the same way as rendered code blocks (app.css).
        syntaxHighlighting(classHighlighter),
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
    const show = (event: MouseEvent | KeyboardEvent) => showContext(event, editor)
    editor.dom.addEventListener('contextmenu', show)
    editor.dom.addEventListener('keydown', show)
    view = editor
    return () => {
      editor.dom.removeEventListener('contextmenu', show)
      editor.dom.removeEventListener('keydown', show)
      pendingPastes.clear()
      editor.destroy()
    }
  })

  $effect(() => view?.dispatch({ effects: editorMode.reconfigure(modeExtensions) }))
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

{#if context}
  {@const { anchor, editor, restoreFocus } = context}
  {#key context}
    <ContextMenu {anchor} entries={contextEntries(editor)} label="Acciones de edición" {restoreFocus}
      onClose={() => { context = null }} />
  {/key}
{/if}
