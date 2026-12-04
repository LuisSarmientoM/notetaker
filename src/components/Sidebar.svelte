<script lang="ts">
  import { untrack } from 'svelte'
  import type { NoteSummary, TagSummary } from '../lib/api'
  import type { ShortcutModifier } from '../lib/shortcuts'
  import { buildSidebar, expandNoteAncestors } from '../lib/sidebar'
  import { titleKey } from '../lib/stores'
  import ActionsMenu from './ActionsMenu.svelte'
  import FolderTree from './FolderTree.svelte'

  let {
    items, tags, activeTitle, activeFolder, collapsed, modifier, onNew,
    onDaily, onSelect, onSearch, onTasks, onTag,
  }: {
    items: NoteSummary[]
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
  } = $props()

  const storageKey = 'notetaker:expanded-folders'
  let expandedFolders = $state(readExpandedFolders())
  const sections = $derived(buildSidebar(items))

  function readExpandedFolders(): Set<string> {
    try {
      const value: unknown = JSON.parse(localStorage.getItem(storageKey) ?? '[]')
      return new Set(Array.isArray(value) ? value.filter((path): path is string => typeof path === 'string') : [])
    } catch {
      return new Set()
    }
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

<aside id="notes-sidebar" aria-label="Notas" hidden={collapsed}>
  <header>
    <strong>Notetaker</strong>
    <ActionsMenu {modifier} {collapsed} {onNew} {onDaily} {onSelect} {onSearch} {onTasks} />
  </header>
  <section aria-labelledby="recent-label">
    <h2 id="recent-label">Recientes</h2>
    {#if sections.recent.length === 0}
      <p>Sin notas</p>
    {:else}
      <ul>
        {#each sections.recent as { title, folder, source } (title)}
          {@const active = activeTitle !== null && titleKey(title) === titleKey(activeTitle)}
          <li>
            <button type="button" class:active aria-current={active ? 'true' : undefined} onclick={() => onSelect(title)}>
              <span class="item-title">{title}{#if source === 'agent'} <span class="agent-badge">agente</span>{/if}</span>
              <span class="recent-folder">{folder || 'Raíz'}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
  <section aria-labelledby="notes-label">
    <h2 id="notes-label">Carpetas</h2>
    {#if sections.tree.folders.length === 0 && sections.tree.notes.length === 0}
      <p>Sin notas</p>
    {:else}
      <FolderTree tree={sections.tree} {expandedFolders} {activeTitle} onToggle={toggleFolder} {onSelect} />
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
  header {
    position: relative; display: flex; gap: 0.25rem; align-items: center; margin-block-end: 1.1rem;
  }
  strong {
    flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
    font-size: 1.15rem;
  }
  @media (max-width: 34rem) {
    aside { padding-inline: 0.375rem; }
  }
  section + section { margin-top: 1.2rem; }
  h2 { font-size: 0.8rem; color: var(--text-muted); margin: 0 0.65rem 0.4rem; }
  ul { list-style: none; margin: 0; padding: 0; }
  li + li { margin-top: 0.15rem; }
  button {
    background: transparent; border: 0; border-radius: 0.4rem;
    width: 100%; text-align: start; display: block; padding: 0.35rem 0.65rem;
  }
  button:hover { background: var(--bg-input); }
  button.active { background: var(--bg-active); }
  .item-title { display: block; overflow-wrap: anywhere; }
  .recent-folder { display: block; color: var(--text-muted); font-size: 0.76rem; overflow-wrap: anywhere; }
  p { margin: 0.45rem 0.65rem; color: var(--text-muted); font-size: 0.82rem; }
  button.tag { display: flex; justify-content: space-between; gap: 0.5rem; color: var(--text-muted); }
</style>
