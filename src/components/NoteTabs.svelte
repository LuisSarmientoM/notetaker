<script lang="ts">
  import { tick } from 'svelte'
  import { noteTabId } from '../lib/noteTabs'
  import { titleKey } from '../lib/stores'

  let { tabs, activeTitle, busy, onSelect, onClose, onLastClose }: {
    tabs: string[]
    activeTitle: string | null
    busy: boolean
    onSelect: (title: string) => void
    onClose: (title: string) => Promise<void>
    onLastClose: () => void
  } = $props()

  const selectedKey = $derived(activeTitle === null ? null : titleKey(activeTitle))
  let strip = $state<HTMLDivElement>()

  function tabButton(title: string) {
    return document.getElementById(noteTabId('tab', title))
  }

  // Reveal a tab opened from the sidebar without scrolling the editor vertically.
  $effect(() => {
    if (!strip || activeTitle === null) return
    const chip = tabButton(activeTitle)?.parentElement
    if (!chip) return
    const visible = strip.getBoundingClientRect()
    const bounds = chip.getBoundingClientRect()
    if (bounds.left < visible.left) strip.scrollLeft += bounds.left - visible.left
    else if (bounds.right > visible.right) strip.scrollLeft += bounds.right - visible.right
  })

  async function close(title: string, index: number) {
    if (busy) return
    const wasSelected = selectedKey === titleKey(title)
    await onClose(title)
    await tick()
    if (tabs.some((tab) => titleKey(tab) === titleKey(title))) return
    const next = (wasSelected ? activeTitle : null) ?? tabs[Math.min(index, tabs.length - 1)]
    if (next === undefined) onLastClose()
    else tabButton(next)?.focus()
  }

  function tabKey(event: KeyboardEvent, title: string, index: number) {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
    let next: number
    switch (event.key) {
      case 'ArrowLeft': next = (index - 1 + tabs.length) % tabs.length; break
      case 'ArrowRight': next = (index + 1) % tabs.length; break
      case 'Home': next = 0; break
      case 'End': next = tabs.length - 1; break
      case 'Delete':
        event.preventDefault()
        void close(title, index)
        return
      default: return
    }
    event.preventDefault()
    tabButton(tabs[next])?.focus()
  }
</script>

<div class="tabs" role="tablist" aria-label="Notas abiertas" bind:this={strip}>
  {#each tabs as title, index (titleKey(title))}
    {@const selected = titleKey(title) === selectedKey}
    <div class="chip" class:selected role="presentation">
      <button type="button" role="tab" id={noteTabId('tab', title)} aria-controls={noteTabId('panel', title)}
        aria-selected={selected} aria-disabled={busy} tabindex={selected || (selectedKey === null && index === 0) ? 0 : -1}
        title={title} onclick={() => { if (!busy) onSelect(title) }} onkeydown={(event) => tabKey(event, title, index)}>
        {title}
      </button>
      <button type="button" class="close" tabindex="-1" aria-disabled={busy} aria-label={`Cerrar pestaña: ${title}`}
        title={`Cerrar pestaña: ${title}`} onclick={() => { void close(title, index) }}>×</button>
    </div>
  {/each}
</div>

<style>
  .tabs {
    position: sticky; top: 0; z-index: 1; display: flex; gap: 0.25rem; overflow-x: auto;
    padding: 0.4rem 0.75rem; border-bottom: 1px solid var(--border); background: var(--bg);
  }
  .chip {
    display: flex; flex: 0 0 auto; min-width: 0; max-width: min(15rem, 70%);
    border: 1px solid var(--border); border-radius: 0.4rem; color: var(--text-muted);
  }
  .chip.selected { border-color: var(--accent); background: var(--bg-active); color: var(--text); }
  button { border: 0; background: transparent; color: inherit; }
  button:hover:not([aria-disabled='true']) { background: var(--bg-input); color: var(--text); }
  button:focus-visible { outline-offset: -2px; }
  button[role='tab'] {
    min-width: 0; padding: 0.35rem 0.55rem; overflow: hidden;
    text-overflow: ellipsis; white-space: nowrap; text-align: start;
  }
  .close { flex: 0 0 auto; min-width: 1.65rem; min-height: 1.65rem; padding: 0 0.3rem; }
</style>
