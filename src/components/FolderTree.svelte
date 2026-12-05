<script lang="ts">
  import { treeLabel } from '../lib/sidebar'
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
        <button type="button" class="folder" title={folder.path} aria-expanded={expanded} aria-haspopup="menu"
          aria-label={`${folder.name}, ${folder.noteCount} ${folder.noteCount === 1 ? 'nota' : 'notas'}`}
          onclick={() => onToggle(folder.path)} oncontextmenu={(event) => onContext(event, { folder: folder.path })}
          onkeydown={(event) => onContext(event, { folder: folder.path })}>
          <svg class="chevron" class:open={expanded} viewBox="0 0 16 16" aria-hidden="true"><path d="M6 4l4 4-4 4" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" /></svg>
          <span class="item-title">{folder.name}</span>
        </button>
        {#if expanded}{@render branches(folder)}{/if}
      </li>
    {/each}
    {#each branch.notes as note (note.title)}
      {@const active = activeTitle !== null && titleKey(note.title) === titleKey(activeTitle)}
      <li>
        <button type="button" class="note" class:active title={note.title} aria-current={active ? 'true' : undefined} aria-haspopup="menu"
          onclick={() => onSelect(note.title)} oncontextmenu={(event) => onContext(event, note)}
          onkeydown={(event) => onContext(event, note)}>
          <span class="item-title">{treeLabel(note.title, note.folder)}</span>
          {#if note.source === 'agent'}<span class="agent-dot" title="Creada por un agente"><span class="visually-hidden">(agente)</span></span>{/if}
        </button>
      </li>
    {/each}
  </ul>
{/snippet}

{@render branches(tree)}

<style>
  ul { list-style: none; margin: 0; padding: 0; }
  ul ul { margin-inline-start: 0.8rem; padding-inline-start: 0.5rem; border-inline-start: 1px solid var(--border); }
  li + li, ul ul { margin-top: 0.1rem; }
  button {
    display: flex; align-items: center; gap: 0.45rem; width: 100%; text-align: start;
    background: transparent; border: 0; border-radius: 0.35rem; padding: 0.4rem 0.5rem;
    color: inherit; font: inherit;
  }
  button:hover:not(.active) { background: var(--bg-input); }
  .folder { color: color-mix(in srgb, var(--text) 78%, var(--text-muted)); }
  .active { background: var(--bg-input); color: var(--text); font-weight: 550; }
  .item-title { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .chevron { flex: none; width: 0.8rem; height: 0.8rem; color: var(--text-muted); transition: transform 120ms; }
  .chevron.open { transform: rotate(90deg); }
  .agent-dot { flex: none; width: 0.4rem; height: 0.4rem; border-radius: 50%; background: var(--accent); opacity: 0.8; }
  .visually-hidden {
    position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap;
  }
</style>
