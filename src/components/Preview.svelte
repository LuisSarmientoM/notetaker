<script lang="ts">
  import { on } from 'svelte/events'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { highlightVersion } from '../lib/codeHighlight'
  import { embedVersion } from '../lib/embeds'
  import { renderNoteMarkdown } from '../lib/markdown'
  import { linkPane, type NoteLinkHandler } from '../lib/splitView'

  let { content, titles, vaultRoot, noteFolder, noteTitle, onNote, onTag, onError, focusLine, onFocusedLine }: {
    content: string
    titles: ReadonlySet<string>
    vaultRoot: string
    noteFolder: string
    noteTitle: string
    focusLine?: { line: number; nonce: number } | null
    onFocusedLine?: (nonce: number) => void
    onNote: NoteLinkHandler
    onTag: (tag: string) => void
    onError: (error: unknown) => void
  } = $props()

  // Redraw once a code grammar or an embedded note finishes loading.
  const html = $derived.by(() => {
    void $highlightVersion
    void $embedVersion
    return renderNoteMarkdown(content, titles, vaultRoot, noteFolder, noteTitle, true)
  })

  let host = $state<HTMLDivElement>()
  let focusedNonce: number | undefined
  $effect(() => {
    void html
    if (!focusLine || focusedNonce === focusLine.nonce) return
    const heading = host?.querySelector<HTMLElement>(`[data-note-heading="${focusLine.line}"]`)
    if (!heading) return
    focusedNonce = focusLine.nonce
    // Unfold every section that contains the target heading.
    for (let fold = heading.closest('details'); fold; fold = fold.parentElement?.closest('details') ?? null) fold.open = true
    heading.focus({ preventScroll: true })
    heading.scrollIntoView({ block: 'center' })
    onFocusedLine?.(focusLine.nonce)
  })

  function follow(event: MouseEvent) {
    if (!(event.target instanceof Element) || !(event.currentTarget instanceof Element)) return
    const anchor = event.target.closest('a')
    if (!anchor || !event.currentTarget.contains(anchor)) return
    event.preventDefault()
    if (anchor.dataset.noteTitle) onNote(anchor.dataset.noteTitle, anchor.dataset.noteSection, linkPane(event))
    else if (anchor.dataset.noteTag) onTag(anchor.dataset.noteTag)
    else {
      const href = anchor.getAttribute('href') ?? ''
      if (/^(https?:|mailto:|tel:)/iu.test(href)) void openUrl(href).catch(onError)
    }
  }
</script>

<!-- The generated anchors retain native keyboard activation. -->
<div class="preview" bind:this={host} {@attach (element) => on(element, 'click', follow)}>
  {@html html}
</div>
