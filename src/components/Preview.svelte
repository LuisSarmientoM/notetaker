<script lang="ts">
  import { on } from 'svelte/events'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { renderMarkdown } from '../lib/markdown'

  let { content, titles, onNote, onTag, onError }: {
    content: string
    titles: ReadonlySet<string>
    onNote: (title: string) => void
    onTag: (tag: string) => void
    onError: (error: unknown) => void
  } = $props()

  const html = $derived(renderMarkdown(content, titles))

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
</style>
