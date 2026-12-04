<script lang="ts">
  import { on } from 'svelte/events'
  import { convertFileSrc } from '@tauri-apps/api/core'
  import { resolveImageSrc } from '../lib/attachments'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { renderMarkdown } from '../lib/markdown'

  let { content, titles, vaultRoot, noteFolder, onNote, onTag, onError }: {
    content: string
    titles: ReadonlySet<string>
    vaultRoot: string
    noteFolder: string
    onNote: (title: string) => void
    onTag: (tag: string) => void
    onError: (error: unknown) => void
  } = $props()

  const html = $derived(renderMarkdown(content, titles, (src) => {
    const path = resolveImageSrc(src, vaultRoot, noteFolder)
    return path === null ? null : convertFileSrc(path)
  }))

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

<style>
  .preview { line-height: 1.65; overflow-wrap: anywhere; }
  .preview :global(> :first-child) { margin-block-start: 0; }
  .preview :global(.wiki-link.broken) { color: var(--link-broken); }
  .preview :global(.note-tag) { color: var(--text-muted); }
  .preview :global(pre) {
    white-space: pre;
    overflow: auto;
    padding: 0.7rem 0.9rem;
    background: var(--bg-input);
    border-radius: 0.4rem;
  }
  .preview :global(code) { font-family: ui-monospace, SFMono-Regular, Consolas, monospace; background: var(--bg-input); }
  .preview :global(blockquote) { margin-inline: 0; padding-inline-start: 1rem; border-inline-start: 2px solid var(--border); }
  .preview :global(hr) { border: 0; border-block-start: 1px solid var(--border); }
  .preview :global(img) { max-width: 100%; }
  .preview :global(table) { display: block; max-width: 100%; overflow-x: auto; border-collapse: collapse; margin-block: 0.8rem; }
  .preview :global(th),
  .preview :global(td) { padding: 0.35rem 0.7rem; border: 1px solid var(--border); text-align: start; vertical-align: top; }
  .preview :global(th) { background: var(--bg-input); font-weight: 600; }
</style>
