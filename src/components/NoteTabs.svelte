<script lang="ts">
  import { tick } from 'svelte'
  import { noteTabId, type NoteTab } from '../lib/noteTabs'
  import { formatShortcut, generalShortcuts, type ShortcutModifier } from '../lib/shortcuts'

  let { tabs, activeTabId, busy, modifier, onSelect, onClose, onNew }: {
    tabs: NoteTab[]
    activeTabId: number | null
    busy: boolean
    modifier: ShortcutModifier
    onSelect: (id: number) => void
    onClose: (id: number) => Promise<void>
    onNew: () => void
  } = $props()

  let strip = $state<HTMLDivElement>()
  const newTabHint = $derived(`Nueva pestaña (${formatShortcut(generalShortcuts.newTab.key, modifier)})`)

  function tabButton(id: number) {
    return document.getElementById(noteTabId('tab', id))
  }

  // Reveal the active tab without scrolling the editor vertically.
  $effect(() => {
    if (!strip || activeTabId === null) return
    const chip = tabButton(activeTabId)?.parentElement
    if (!chip) return
    const visible = strip.getBoundingClientRect()
    const bounds = chip.getBoundingClientRect()
    if (bounds.left < visible.left) strip.scrollLeft += bounds.left - visible.left
    else if (bounds.right > visible.right) strip.scrollLeft += bounds.right - visible.right
  })

  async function close(id: number, index: number) {
    if (busy) return
    const wasSelected = activeTabId === id
    await onClose(id)
    if (wasSelected) return // The same parent handler restores focus after Cmd+W.
    await tick()
    if (tabs.some((tab) => tab.id === id)) return
    const next = tabs[Math.min(index, tabs.length - 1)]
    if (next) tabButton(next.id)?.focus()
  }

  function tabKey(event: KeyboardEvent, id: number, index: number) {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
    let next: number
    switch (event.key) {
      case 'ArrowLeft': next = (index - 1 + tabs.length) % tabs.length; break
      case 'ArrowRight': next = (index + 1) % tabs.length; break
      case 'Home': next = 0; break
      case 'End': next = tabs.length - 1; break
      case 'Delete':
        event.preventDefault()
        void close(id, index)
        return
      default: return
    }
    event.preventDefault()
    tabButton(tabs[next].id)?.focus()
  }
</script>

<div class="bar">
  {#if tabs.length}
    <div class="tabs" role="tablist" aria-label="Notas abiertas" bind:this={strip}>
      {#each tabs as { id, title }, index (id)}
        {@const label = title ?? 'Sin nota'}
        {@const selected = id === activeTabId}
        <div class="chip" class:selected role="presentation">
          <button type="button" role="tab" id={noteTabId('tab', id)} aria-controls={noteTabId('panel', id)}
            aria-selected={selected} aria-disabled={busy} tabindex={selected || (activeTabId === null && index === 0) ? 0 : -1}
            title={label} onclick={() => { if (!busy) onSelect(id) }} onkeydown={(event) => tabKey(event, id, index)}>
            {label}
          </button>
          <button type="button" class="close" tabindex="-1" aria-disabled={busy} aria-label={`Cerrar pestaña: ${label}`}
            title={`Cerrar pestaña: ${label}`} onclick={() => { void close(id, index) }}>×</button>
        </div>
      {/each}
    </div>
  {/if}
  <button type="button" id="new-note-tab" class="add" aria-disabled={busy} aria-label="Nueva pestaña"
    title={newTabHint} onclick={() => { if (!busy) onNew() }}>+</button>
</div>

<style>
  .bar {
    position: sticky; top: 0; z-index: 1; display: flex; align-items: flex-start; gap: 0.25rem;
    padding: 0.4rem 0.75rem; border-bottom: 1px solid var(--border); background: var(--bg);
  }
  .tabs { display: flex; min-width: 0; gap: 0.25rem; overflow-x: auto; }
  /* A cap relative to the strip would leave the space of the untruncated title before +. */
  .chip {
    display: flex; flex: 0 0 auto; min-width: 0; max-width: min(15rem, 52vw);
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
  .add { flex: 0 0 auto; width: 1.9rem; height: 1.9rem; border-radius: 0.4rem; color: var(--accent); font-size: 1.15rem; }
</style>
