<script lang="ts">
  import { untrack } from 'svelte'
  import type { TagSummary } from '../lib/api'
  import { formatShortcut, generalShortcuts, type ShortcutModifier } from '../lib/shortcuts'
  import { buildNoteTree, folderAncestors, type TreeNote } from '../lib/tree'
  import FolderTree from './FolderTree.svelte'

  let {
    items,
    tags,
    activeTitle,
    activeFolder,
    collapsed,
    modifier,
    onNew,
    onDaily,
    onSelect,
    onSearch,
    onTasks,
    onTag,
    onCollapse,
  }: {
    items: TreeNote[]
    tags: TagSummary[]
    activeTitle: string | null
    activeFolder: string
    collapsed: boolean
    modifier: ShortcutModifier
    onNew: (folder?: string) => void
    onDaily: () => void
    onSelect: (title: string) => void
    onSearch: () => void
    onTasks: () => void
    onTag: (tag: string) => void
    onCollapse: () => void
  } = $props()

  const storageKey = 'notetaker:collapsed-folders'
  let collapsedFolders = $state(readCollapsedFolders())
  const tree = $derived(buildNoteTree(items))

  function readCollapsedFolders(): Set<string> {
    try {
      const value: unknown = JSON.parse(localStorage.getItem(storageKey) ?? '[]')
      return new Set(Array.isArray(value) ? value.filter((path): path is string => typeof path === 'string') : [])
    } catch {
      return new Set()
    }
  }

  function toggleFolder(path: string) {
    const next = new Set(collapsedFolders)
    if (!next.delete(path)) next.add(path)
    collapsedFolders = next
  }

  $effect(() => {
    if (activeTitle === null) return
    const ancestors = folderAncestors(activeFolder)
    // Reopen on navigation, not when the user manually collapses the current folder.
    untrack(() => {
      if (ancestors.some((path) => collapsedFolders.has(path))) {
        const next = new Set(collapsedFolders)
        for (const path of ancestors) next.delete(path)
        collapsedFolders = next
      }
    })
  })

  $effect(() => {
    const paths = [...collapsedFolders]
    try { localStorage.setItem(storageKey, JSON.stringify(paths)) } catch { /* Storage is optional. */ }
  })
</script>

<aside id="notes-sidebar" aria-label="Notas" hidden={collapsed}>
  <header>
    <strong>Notetaker</strong>
    <div class="header-actions">
      <button class="new" type="button" onclick={() => onNew()} aria-label="Nueva nota" title="Nueva nota">+</button>
      <button class="daily" type="button" onclick={onDaily} title={`Nota del día (${formatShortcut(generalShortcuts.daily.key, modifier)})`}>Hoy</button>
      <button id="collapse-sidebar" class="collapse" type="button" onclick={onCollapse} aria-label="Ocultar barra lateral"
        title={`Ocultar barra lateral (${formatShortcut(generalShortcuts.sidebar.key, modifier)})`}
        aria-controls="notes-sidebar" aria-expanded="true">«</button>
    </div>
  </header>
  <button type="button" class="search" aria-haspopup="dialog" onclick={() => onSearch()}>
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
      <circle cx="10.5" cy="10.5" r="6.5" />
      <path d="m16 16 5 5" />
    </svg>
    <span>Buscar {formatShortcut(generalShortcuts.search.key, modifier)}</span>
  </button>
  <button type="button" class="search tasks" aria-haspopup="dialog" onclick={onTasks}>
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
      <rect x="4" y="4" width="16" height="16" rx="2" />
      <path d="m8 12 3 3 5-6" />
    </svg>
    <span>Tareas {formatShortcut(generalShortcuts.tasks.key, modifier)}</span>
  </button>
  <section aria-labelledby="notes-label">
    <h2 id="notes-label">Todas las notas</h2>
    {#if items.length === 0}
      <p>Sin notas</p>
    {:else}
      <FolderTree {tree} {collapsedFolders} {activeTitle} onToggle={toggleFolder} {onNew} {onSelect} />
    {/if}
  </section>
  <section aria-labelledby="tags-label">
    <h2 id="tags-label">Etiquetas</h2>
    <ul>
      {#each tags as { tag, count } (tag)}
        <li>
          <button type="button" class="tag" aria-haspopup="dialog" onclick={() => onTag(tag)}>
            <span class="item-title">#{tag}</span>
            <span>{count}</span>
          </button>
        </li>
      {/each}
    </ul>
  </section>
</aside>

<style>
  aside {
    min-width: 0;
    background: var(--bg-sidebar);
    border-inline-end: 1px solid var(--border);
    padding: 1.15rem 0.75rem;
    overflow: auto;
  }
  header { display: flex; flex-wrap: nowrap; gap: 0.25rem; align-items: center; }
  strong {
    flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
    font-size: 1.15rem;
  }
  .header-actions { display: flex; flex: none; gap: 0.25rem; }
  button { background: transparent; border: 0; border-radius: 0.4rem; }
  .header-actions button {
    display: grid; place-items: center; width: 1.5rem; height: 1.5rem; padding: 0;
    color: var(--text-muted); line-height: 1; white-space: nowrap;
  }
  .collapse:hover, .daily:hover { background: var(--bg-input); }
  .header-actions .daily { font-size: 0.75rem; }
  .header-actions .new {
    background: var(--accent);
    color: var(--bg-input);
    font-size: 1.35rem;
    font-weight: 600;
  }
  @media (max-width: 34rem) {
    aside { padding-inline: 0.375rem; }
  }
  .search {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    width: calc(100% - 0.7rem);
    text-align: start;
    margin: 0.95rem 0.35rem 0.4rem;
    padding: 0.5rem 0.65rem;
    border-radius: 0.4rem;
    background: var(--bg-input);
    color: var(--text-muted);
  }
  .tasks { margin-top: 0; margin-bottom: 1.45rem; }
  .search:hover { color: var(--text); }
  svg { flex: none; }
  section + section { margin-top: 1.45rem; }
  h2 { font-size: 0.8rem; color: var(--text-muted); margin: 0 0.65rem 0.4rem; }
  ul { list-style: none; margin: 0; padding: 0; }
  li + li { margin-top: 0.15rem; }
  li button {
    width: 100%;
    text-align: start;
    display: block;
    padding: 0.45rem 0.65rem;
  }
  li button:hover { background: var(--bg-input); }
  .item-title { display: block; overflow-wrap: anywhere; }
  p { margin: 0.45rem 0.65rem; color: var(--text-muted); font-size: 0.82rem; }
  li button.tag { display: flex; justify-content: space-between; gap: 0.5rem; color: var(--text-muted); }
</style>
