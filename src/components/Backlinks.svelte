<script lang="ts">
  import { linkPane, type NoteLinkHandler } from '../lib/splitView'

  let { titles, onSelect }: { titles: string[]; onSelect: NoteLinkHandler } = $props()
</script>

<details>
  <summary>{titles.length === 1 ? '1 referencia a esta nota' : `${titles.length} referencias a esta nota`}</summary>
  {#if titles.length}
    <ul>
      {#each titles as title (title)}
        <li><button type="button" onclick={(event) => onSelect(title, undefined, linkPane(event))}>{title}</button></li>
      {/each}
    </ul>
  {/if}
</details>

<style>
  details { margin-top: 1.5rem; color: var(--text-muted); }
  summary { cursor: pointer; list-style: none; }
  summary::-webkit-details-marker { display: none; }
  summary::before { content: '▸'; color: var(--accent); margin-inline-end: 0.5rem; }
  details[open] summary::before { content: '▾'; }
  ul { margin-block: 0.35rem 0; padding-inline-start: 1.5rem; }
  button { padding: 0.2rem 0; border: 0; background: transparent; color: var(--link); text-align: start; }
</style>
