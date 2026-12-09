<script lang="ts">
  import type { OutlineHeading } from '../lib/outline'

  let { headings, busy, onSelect }: {
    headings: OutlineHeading[]
    busy: boolean
    onSelect: (line: number) => void
  } = $props()
</script>

<nav aria-labelledby="outline-title">
  <h2 id="outline-title">Esquema de la nota</h2>
  {#if headings.length === 0}
    <p>Sin encabezados</p>
  {:else}
    <ul role="list">
      {#each headings as { level, text, line } (line)}
        <li>
          <button type="button" style:--depth={level - 1} disabled={busy} onclick={() => onSelect(line)}>
            {text}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</nav>

<style>
  nav {
    overflow: auto; padding: 0.85rem 0.65rem; border-inline-start: 1px solid var(--border);
    background: var(--bg-sidebar); color: var(--text);
  }
  h2, p { margin: 0 0.4rem 0.55rem; font-size: 0.85rem; color: var(--text-muted); }
  ul { margin: 0; padding: 0; list-style: none; }
  button {
    display: block; width: 100%; padding: 0.35rem 0.4rem;
    padding-inline-start: calc(0.4rem + var(--depth) * 0.45rem);
    border: 0; border-radius: 0.35rem; background: transparent; color: inherit;
    text-align: start; overflow-wrap: anywhere;
  }
  button:is(:hover, :focus-visible):not(:disabled) { background: var(--bg-active); }
</style>
