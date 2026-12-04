<script lang="ts">
  import { titleKey } from '../lib/stores'
  import type { NoteBranch } from '../lib/tree'

  let {
    tree, collapsedFolders, activeTitle, onToggle, onNew, onSelect,
  }: {
    tree: NoteBranch
    collapsedFolders: ReadonlySet<string>
    activeTitle: string | null
    onToggle: (path: string) => void
    onNew: (folder: string) => void
    onSelect: (title: string) => void
  } = $props()
</script>

{#snippet branches(branch: NoteBranch)}
  <ul>
    {#each branch.folders as folder (folder.path)}
      {@const expanded = !collapsedFolders.has(folder.path)}
      <li>
        <div class="folder-row">
          <button type="button" class="folder" aria-expanded={expanded} onclick={() => onToggle(folder.path)}>
            <span aria-hidden="true">{expanded ? '▾' : '▸'}</span>
            <span class="item-title">{folder.name}</span>
          </button>
          <button type="button" class="folder-new" aria-label={`Nueva nota en ${folder.path}`}
            title={`Nueva nota en ${folder.path}`} onclick={() => onNew(folder.path)}>+</button>
        </div>
        {#if expanded}{@render branches(folder)}{/if}
      </li>
    {/each}
    {#each branch.notes as note (note.title)}
      {@const active = activeTitle !== null && titleKey(note.title) === titleKey(activeTitle)}
      <li>
        <button type="button" class="note" class:active aria-current={active ? 'true' : undefined} onclick={() => onSelect(note.title)}>
          <span class="note-label">
            <span class="item-title">{note.title}</span>
            {#if note.source === 'agent'}<span class="agent">agente</span>{/if}
          </span>
          {#if note.snippet}<span class="snippet">{note.snippet}</span>{/if}
        </button>
      </li>
    {/each}
  </ul>
{/snippet}

{@render branches(tree)}

<style>
  ul { list-style: none; margin: 0; padding: 0; }
  ul ul { padding-inline-start: 0.75rem; }
  li + li { margin-top: 0.15rem; }
  button { background: transparent; border: 0; border-radius: 0.4rem; }
  button:hover:not(.active) { background: var(--bg-input); }
  .folder-row, .folder, .note-label { display: flex; align-items: center; gap: 0.4rem; }
  .folder, .note { text-align: start; padding: 0.45rem 0.65rem; }
  .folder { flex: 1; min-width: 0; }
  .folder-new { opacity: 0; padding: 0.35rem 0.55rem; color: var(--text-muted); }
  .folder-row:hover .folder-new, .folder-row:focus-within .folder-new { opacity: 1; }
  @media (hover: none) { .folder-new { opacity: 1; } }
  .note { display: block; width: 100%; }
  .active { background: var(--bg-active); }
  .item-title, .snippet { display: block; overflow-wrap: anywhere; }
  .note-label { flex-wrap: wrap; }
  .snippet { color: var(--text-muted); font-size: 0.82rem; }
  .agent {
    background: var(--bg-input); color: var(--text-muted);
    border-radius: 1rem; padding: 0.1rem 0.35rem; font-size: 0.7rem;
  }
</style>
