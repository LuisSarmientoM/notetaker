<script lang="ts">
  import { untrack } from 'svelte'
  import type { NoteSummary } from '../lib/api'
  import { menuAnchor, pinMenuEntry, type MenuEntry, type Point } from '../lib/contextMenu'
  import type { ShortcutModifier } from '../lib/shortcuts'
  import { buildSidebar, expandNoteAncestors } from '../lib/sidebar'
  import { titleKey } from '../lib/stores'
  import ActionsMenu from './ActionsMenu.svelte'
  import ContextMenu from './ContextMenu.svelte'
  import FolderTree from './FolderTree.svelte'

  let {
    items, pins, pinnedKeys, activeTitle, activeFolder, collapsed, busy, modifier, onNew,
    onDaily, onSelect, onTemplate, onSearch, onTasks, onReminders, onBackup, onRename, onMove, onDelete, onSetPinned,
  }: {
    items: NoteSummary[]
    pins: string[]
    pinnedKeys: ReadonlySet<string>
    activeTitle: string | null
    activeFolder: string
    collapsed: boolean
    busy: boolean
    modifier: ShortcutModifier
    onNew: (folder?: string) => void
    onDaily: () => void
    onSelect: (title: string) => void
    onTemplate: (title: string) => void
    onSearch: () => void
    onTasks: () => void
    onReminders: () => void
    onBackup: () => void
    onRename: (title: string) => void
    onMove: (title: string) => void
    onDelete: (title: string) => void
    onSetPinned: (title: string, pinned: boolean) => void
  } = $props()

  const storageKey = 'notetaker:expanded-folders'
  const viewKey = 'notetaker:sidebar-view'
  type View = 'recent' | 'folders'
  let expandedFolders = $state(readExpandedFolders())
  let view = $state<View>(readView())
  const sections = $derived(buildSidebar(items))
  const pinnedNotes = $derived.by(() => {
    const byTitle = new Map(items.map((item) => [titleKey(item.title), item]))
    return pins.flatMap((title) => {
      const item = byTitle.get(titleKey(title))
      return item ? [item] : []
    })
  })
  type MenuTarget = { title: string; folder: string; inFooter?: boolean } | { folder: string }
  let context = $state.raw<{ anchor: Point; target: MenuTarget; trigger: HTMLElement } | null>(null)

  function showContext(event: MouseEvent | KeyboardEvent, target: MenuTarget) {
    const trigger = event.currentTarget
    if (!(trigger instanceof HTMLElement) || busy) return
    const anchor = menuAnchor(event, trigger)
    if (!anchor) return
    event.preventDefault()
    context = { anchor, target, trigger }
  }

  function contextEntries(target: MenuTarget): MenuEntry[] {
    const add = { label: 'Nueva nota aquí', run: () => onNew(target.folder) }
    if (!('title' in target)) return [add]
    const { title } = target
    return [
      { label: 'Abrir', run: () => onSelect(title) },
      { label: 'Renombrar', run: () => onRename(title) },
      { label: 'Mover…', run: () => onMove(title) },
      pinMenuEntry(title, pinnedKeys.has(titleKey(title)), (title, pinned) => {
        if (!pinned && target.inFooter) document.getElementById(`sidebar-tab-${view}`)?.focus()
        onSetPinned(title, pinned)
      }),
      add,
      null,
      { label: 'Eliminar', run: () => onDelete(title), danger: true },
    ]
  }

  $effect(() => {
    if (collapsed || busy) context = null
  })

  function readExpandedFolders(): Set<string> {
    try {
      const value: unknown = JSON.parse(localStorage.getItem(storageKey) ?? '[]')
      return new Set(Array.isArray(value) ? value.filter((path): path is string => typeof path === 'string') : [])
    } catch {
      return new Set()
    }
  }

  function readView(): View {
    try { return localStorage.getItem(viewKey) === 'recent' ? 'recent' : 'folders' } catch { return 'folders' }
  }

  function setView(next: View) {
    view = next
    try { localStorage.setItem(viewKey, next) } catch { /* Storage is optional. */ }
  }

  function moveView(event: KeyboardEvent) {
    if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return
    event.preventDefault()
    setView(view === 'recent' ? 'folders' : 'recent')
    document.getElementById(`sidebar-tab-${view}`)?.focus()
  }

  function toggleFolder(path: string) {
    const next = new Set(expandedFolders)
    if (!next.delete(path)) next.add(path)
    expandedFolders = next
  }

  $effect(() => {
    if (activeTitle === null) return
    const folder = activeFolder
    // Reopen on navigation, not when the user manually collapses the current folder.
    untrack(() => { expandedFolders = expandNoteAncestors(expandedFolders, folder) })
  })

  $effect(() => {
    const paths = [...expandedFolders]
    try { localStorage.setItem(storageKey, JSON.stringify(paths)) } catch { /* Storage is optional. */ }
  })
</script>

{#snippet tab(id: View, label: string)}
  <button type="button" role="tab" id={`sidebar-tab-${id}`} aria-selected={view === id} aria-controls="sidebar-panel"
    tabindex={view === id ? 0 : -1} onclick={() => setView(id)} onkeydown={moveView}>{label}</button>
{/snippet}

{#snippet noteRow({ title, folder, source }: NoteSummary, inFooter = false)}
  {@const active = activeTitle !== null && titleKey(title) === titleKey(activeTitle)}
  <li>
    <button type="button" class="row" class:active aria-current={active ? 'true' : undefined} aria-haspopup="menu"
      title={folder ? `${folder}/${title}` : title}
      onclick={() => onSelect(title)} oncontextmenu={(event) => showContext(event, { title, folder, inFooter })}
      onkeydown={(event) => showContext(event, { title, folder, inFooter })}>
      <span class="item-title">{title}</span>
      {#if source === 'agent'}<span class="agent-dot" title="Creada por un agente"><span class="visually-hidden">(agente)</span></span>{/if}
    </button>
  </li>
{/snippet}

<aside id="notes-sidebar" aria-label="Notas" hidden={collapsed}>
  <header>
    <strong>sarmu notes</strong>
    <ActionsMenu {modifier} {collapsed} {onNew} {onDaily} {onTemplate} {onSearch} {onTasks} {onReminders} {onBackup} />
  </header>
  <div class="views" role="tablist" aria-label="Vista del panel">
    {@render tab('recent', 'Recientes')}
    {@render tab('folders', 'Carpetas')}
  </div>
  <div class="scroll" id="sidebar-panel" role="tabpanel" aria-labelledby={`sidebar-tab-${view}`}>
    {#if view === 'recent'}
      {#if sections.recent.length === 0}
        <p>Sin notas</p>
      {:else}
        <ul>
          {#each sections.recent as note (note.title)}
            {@render noteRow(note)}
          {/each}
        </ul>
      {/if}
    {:else if sections.tree.folders.length === 0 && sections.tree.notes.length === 0}
      <p>Sin notas</p>
    {:else}
      <FolderTree tree={sections.tree} {expandedFolders} {activeTitle} onToggle={toggleFolder} {onSelect} onContext={showContext} />
    {/if}
  </div>
  {#if pinnedNotes.length}
    <footer aria-labelledby="pinned-notes-label">
      <h2 id="pinned-notes-label">Fijadas</h2>
      <ul>
        {#each pinnedNotes as note (note.title)}
          {@render noteRow(note, true)}
        {/each}
      </ul>
    </footer>
  {/if}
</aside>

{#if context}
  {@const { anchor, target, trigger } = context}
  {#key context}
    <ContextMenu {anchor} entries={contextEntries(target)} label={'title' in target ? `Acciones de ${target.title}` : `Acciones de ${target.folder}`}
      restoreFocus={() => trigger.focus({ preventScroll: true })} onClose={() => { context = null }} />
  {/key}
{/if}

<style>
  aside {
    min-width: 0; min-height: 0;
    display: flex; flex-direction: column;
    background: var(--bg-sidebar);
    border-inline-end: 1px solid var(--border);
    font-size: 0.9rem;
  }
  aside[hidden] { display: none; }
  header {
    position: relative; display: flex; gap: 0.25rem; align-items: center;
    padding: 1.1rem 0.6rem 0.85rem 1.1rem;
  }
  strong {
    flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
    font-size: 1rem; font-weight: 650;
  }
  .views {
    display: grid; grid-template-columns: 1fr 1fr; gap: 0.15rem;
    margin: 0 0.75rem 0.9rem; padding: 0.2rem; border-radius: 0.5rem;
    background: color-mix(in srgb, var(--bg-input) 70%, var(--bg-sidebar));
  }
  .views button {
    padding: 0.35rem 0.5rem; border-radius: 0.35rem; text-align: center;
    color: var(--text-muted); font-size: 0.85rem;
  }
  .views button:hover { background: transparent; color: var(--text); }
  .views button[aria-selected="true"] {
    background: var(--bg-input); color: var(--text); box-shadow: 0 1px 2px rgb(0 0 0 / 0.25);
  }
  .scroll { flex: 1; min-height: 0; overflow: auto; padding: 0 0.6rem 1rem; }
  footer { max-block-size: 40%; overflow: auto; border-block-start: 1px solid var(--border); padding: 0.6rem; }
  h2 { margin: 0 0.5rem 0.3rem; color: var(--text-muted); font-size: 0.82rem; font-weight: 600; }
  ul { list-style: none; margin: 0; padding: 0; }
  li + li { margin-top: 0.1rem; }
  button {
    background: transparent; border: 0; border-radius: 0.35rem; color: inherit; font: inherit;
    width: 100%; text-align: start; display: block; padding: 0.4rem 0.5rem;
  }
  button:hover { background: var(--bg-input); }
  .row { display: flex; align-items: center; gap: 0.5rem; }
  .row.active { background: var(--bg-input); color: var(--text); }
  .item-title { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .agent-dot { flex: none; width: 0.4rem; height: 0.4rem; border-radius: 50%; background: var(--accent); opacity: 0.8; }
  p { margin: 0.25rem 0.5rem; color: var(--text-muted); font-size: 0.82rem; }
  .visually-hidden {
    position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap;
  }
</style>
