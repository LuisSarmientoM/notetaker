<script lang="ts">
  import { untrack } from 'svelte'
  import type { TagSummary } from '../lib/api'
  import { buildNoteTree, folderAncestors, type TreeNote } from '../lib/tree'
  import FolderTree from './FolderTree.svelte'

  let {
    items,
    tags,
    activeTitle,
    activeFolder,
    selectedTag,
    collapsed,
    query = $bindable(''),
    searchInput = $bindable(null),
    onNew,
    onSelect,
    onFilter,
    onCollapse,
  }: {
    items: TreeNote[]
    tags: TagSummary[]
    activeTitle: string | null
    activeFolder: string
    selectedTag: string | null
    collapsed: boolean
    query?: string
    searchInput?: HTMLInputElement | null
    onNew: (folder?: string) => void
    onSelect: (title: string) => void
    onFilter: (tag: string | null) => void
    onCollapse: () => void
  } = $props()

  const storageKey = 'notetaker:collapsed-folders'
  let collapsedFolders = $state(readCollapsedFolders())
  // Keep search ranking and snippets; use the tree for the note list and tag filters.
  const tree = $derived(query.trim() ? { folders: [], notes: items } : buildNoteTree(items))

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
      <button id="collapse-sidebar" class="collapse" type="button" onclick={onCollapse} aria-label="Ocultar barra lateral"
        title="Ocultar barra lateral (⌘/Ctrl+B)" aria-controls="notes-sidebar" aria-expanded="true">«</button>
    </div>
  </header>
  <label class="search">
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
      <circle cx="10.5" cy="10.5" r="6.5" />
      <path d="m16 16 5 5" />
    </svg>
    <input type="search" bind:this={searchInput} bind:value={query} placeholder="Buscar notas" aria-label="Buscar notas" />
  </label>
  <section aria-labelledby="notes-label">
    <h2 id="notes-label">Todas las notas</h2>
    {#if selectedTag}
      <button type="button" class="clear" onclick={() => onFilter(null)} aria-label="Quitar filtro de etiqueta">
        #{selectedTag} ×
      </button>
    {/if}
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
          <button type="button" class="tag" class:active={selectedTag === tag} aria-pressed={selectedTag === tag}
            onclick={() => onFilter(selectedTag === tag ? null : tag)}>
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
  header { display: flex; flex-wrap: wrap; gap: 0.35rem; align-items: center; justify-content: space-between; padding: 0 0.35rem; }
  strong { font-size: 1.15rem; }
  .header-actions { display: flex; gap: 0.35rem; }
  button { background: transparent; border: 0; border-radius: 0.4rem; }
  .collapse { width: 2rem; color: var(--text-muted); }
  .collapse:hover { background: var(--bg-input); }
  .new {
    background: var(--accent);
    color: var(--bg-input);
    width: 2rem;
    height: 2rem;
    font-size: 1.35rem;
    line-height: 1;
    font-weight: 600;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    margin: 0.95rem 0.35rem 1.45rem;
    padding: 0.5rem 0.65rem;
    border-radius: 0.4rem;
    background: var(--bg-input);
    color: var(--text-muted);
  }
  .search:focus-within { outline: 2px solid var(--link); }
  svg { flex: none; }
  input { width: 100%; padding: 0; color: var(--text); background: transparent; border: 0; outline: none; }
  input::placeholder { color: var(--text-muted); opacity: 1; }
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
  li button:hover:not(.active), .clear:hover { background: var(--bg-input); }
  .active { background: var(--bg-active); }
  .clear { color: var(--text-muted); margin: 0 0.35rem 0.35rem; overflow-wrap: anywhere; }
  .item-title { display: block; overflow-wrap: anywhere; }
  p { margin: 0.45rem 0.65rem; color: var(--text-muted); font-size: 0.82rem; }
  li button.tag { display: flex; justify-content: space-between; gap: 0.5rem; color: var(--text-muted); }
</style>
