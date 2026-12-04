<script lang="ts">
  import type { TagSummary } from '../lib/api'
  import { titleKey } from '../lib/stores'

  let {
    items,
    tags,
    activeTitle,
    selectedTag,
    query = $bindable(''),
    searchInput = $bindable(null),
    onNew,
    onSelect,
    onFilter,
  }: {
    items: { title: string; snippet?: string }[]
    tags: TagSummary[]
    activeTitle: string | null
    selectedTag: string | null
    query?: string
    searchInput?: HTMLInputElement | null
    onNew: () => void
    onSelect: (title: string) => void
    onFilter: (tag: string | null) => void
  } = $props()
</script>

<aside aria-label="Notas">
  <header>
    <strong>Notetaker</strong>
    <button class="new" type="button" onclick={onNew} aria-label="Nueva nota" title="Nueva nota">+</button>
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
      <ul>
        {#each items as item (item.title)}
          {@const active = activeTitle !== null && titleKey(item.title) === titleKey(activeTitle)}
          <li>
            <button type="button" class:active aria-current={active ? 'true' : undefined} onclick={() => onSelect(item.title)}>
              <span class="item-title">{item.title}</span>
              {#if item.snippet}<span class="snippet">{item.snippet}</span>{/if}
            </button>
          </li>
        {/each}
      </ul>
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
  header { display: flex; align-items: center; justify-content: space-between; padding: 0 0.35rem; }
  strong { font-size: 1.15rem; }
  button { background: transparent; border: 0; border-radius: 0.4rem; }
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
  .item-title, .snippet { display: block; overflow-wrap: anywhere; }
  .snippet, p { color: var(--text-muted); font-size: 0.82rem; }
  p { margin: 0.45rem 0.65rem; }
  li button.tag { display: flex; justify-content: space-between; gap: 0.5rem; color: var(--text-muted); }
</style>
