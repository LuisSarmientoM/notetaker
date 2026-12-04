<script lang="ts">
  import { titleKey } from '../lib/stores'
  import type { NoteBranch } from '../lib/tree'

  let {
    tree, expandedFolders, activeTitle, onToggle, onSelect, onContext,
  }: {
    tree: NoteBranch
    expandedFolders: ReadonlySet<string>
    activeTitle: string | null
    onToggle: (path: string) => void
    onSelect: (title: string) => void
    onContext: (event: MouseEvent | KeyboardEvent, target: { title: string; folder: string } | { folder: string }) => void
  } = $props()
</script>

{#snippet branches(branch: NoteBranch)}
  <ul>
    {#each branch.folders as folder (folder.path)}
      {@const expanded = expandedFolders.has(folder.path)}
      <li>
        <button type="button" class="folder" aria-expanded={expanded} aria-haspopup="menu"
          aria-label={`${folder.name}, ${folder.noteCount} ${folder.noteCount === 1 ? 'nota' : 'notas'}`}
          onclick={() => onToggle(folder.path)} oncontextmenu={(event) => onContext(event, { folder: folder.path })}
          onkeydown={(event) => onContext(event, { folder: folder.path })}>
          <span class="chevron" aria-hidden="true">{expanded ? '▾' : '▸'}</span>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">
            <path d="M3 6a2 2 0 0 1 2-2h4l2 3h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
          </svg>
          <span class="item-title">{folder.name}</span>
          <span class="count" aria-hidden="true">{folder.noteCount}</span>
        </button>
        {#if expanded}{@render branches(folder)}{/if}
      </li>
    {/each}
    {#each branch.notes as note (note.title)}
      {@const active = activeTitle !== null && titleKey(note.title) === titleKey(activeTitle)}
      <li>
        <button type="button" class="note" class:active aria-current={active ? 'true' : undefined} aria-haspopup="menu"
          onclick={() => onSelect(note.title)} oncontextmenu={(event) => onContext(event, note)}
          onkeydown={(event) => onContext(event, note)}>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">
            <path d="M6 3h8l4 4v14H6z M14 3v5h4 M9 12h6 M9 16h6" />
          </svg>
          <span class="item-title">{note.title}{#if note.source === 'agent'} <span class="agent-badge">agente</span>{/if}</span>
        </button>
      </li>
    {/each}
  </ul>
{/snippet}

{@render branches(tree)}

<style>
  ul { list-style: none; margin: 0; padding: 0; }
  ul ul { margin-inline-start: 0.95rem; padding-inline-start: 0.4rem; border-inline-start: 1px solid var(--border); }
  li + li { margin-top: 0.15rem; }
  button {
    display: flex; align-items: baseline; gap: 0.35rem; width: 100%; text-align: start;
    background: transparent; border: 0; border-radius: 0.4rem; padding: 0.35rem 0.45rem;
  }
  button:hover:not(.active) { background: var(--bg-input); }
  .active { background: var(--bg-active); }
  .note { padding-inline-start: 1.3rem; }
  .item-title { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .chevron, .count, svg { color: var(--text-muted); flex: none; }
  .chevron, .count { font-size: 0.75rem; }
  svg { align-self: flex-start; margin-block-start: 0.15em; width: 1em; height: 1em; }
</style>
