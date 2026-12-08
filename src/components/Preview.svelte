<script lang="ts">
  import { on } from 'svelte/events'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { highlightVersion } from '../lib/codeHighlight'
  import { embedVersion } from '../lib/embeds'
  import { renderNoteMarkdown } from '../lib/markdown'

  let { content, titles, vaultRoot, noteFolder, noteTitle, onNote, onTag, onError }: {
    content: string
    titles: ReadonlySet<string>
    vaultRoot: string
    noteFolder: string
    noteTitle: string
    onNote: (title: string, section?: string) => void
    onTag: (tag: string) => void
    onError: (error: unknown) => void
  } = $props()

  // Redraw once a code grammar or an embedded note finishes loading.
  const html = $derived.by(() => {
    void $highlightVersion
    void $embedVersion
    return renderNoteMarkdown(content, titles, vaultRoot, noteFolder, noteTitle)
  })

  function follow(event: MouseEvent) {
    if (!(event.target instanceof Element) || !(event.currentTarget instanceof Element)) return
    const anchor = event.target.closest('a')
    if (!anchor || !event.currentTarget.contains(anchor)) return
    event.preventDefault()
    if (anchor.dataset.noteTitle) onNote(anchor.dataset.noteTitle, anchor.dataset.noteSection)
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
