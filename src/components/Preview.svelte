<script lang="ts">
  import { on } from 'svelte/events'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { highlightVersion } from '../lib/codeHighlight'
  import { renderNoteMarkdown } from '../lib/markdown'

  let { content, titles, vaultRoot, noteFolder, onNote, onTag, onError }: {
    content: string
    titles: ReadonlySet<string>
    vaultRoot: string
    noteFolder: string
    onNote: (title: string) => void
    onTag: (tag: string) => void
    onError: (error: unknown) => void
  } = $props()

  // Redraw once a code block's grammar finishes loading.
  const html = $derived.by(() => {
    void $highlightVersion
    return renderNoteMarkdown(content, titles, vaultRoot, noteFolder)
  })

  function follow(event: MouseEvent) {
    if (!(event.target instanceof Element) || !(event.currentTarget instanceof Element)) return
    const anchor = event.target.closest('a')
    if (!anchor || !event.currentTarget.contains(anchor)) return
    event.preventDefault()
    if (anchor.dataset.noteTitle) onNote(anchor.dataset.noteTitle)
    else if (anchor.dataset.noteTag) onTag(anchor.dataset.noteTag)
    else {
      const href = anchor.getAttribute('href') ?? ''
      if (/^(https?:|mailto:|tel:)/iu.test(href)) void openUrl(href).catch(onError)
    }
  }
</script>

<!-- The generated anchors retain native keyboard activation. -->
<div class="preview" {@attach (element) => on(element, 'click', follow)}>
  {@html html}
</div>
