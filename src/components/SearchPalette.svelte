<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { api, type SearchResult } from '../lib/api'
  import { recentNotes, wrapSelection } from '../lib/search'
  import { notes, titleKey } from '../lib/stores'

  let { initialQuery, refreshVersion, onSelect, onClose }: {
    initialQuery: string
    refreshVersion: number
    onSelect: (title: string) => void
    onClose: () => void
  } = $props()

  let query = $state(untrack(() => initialQuery))
  let selection = $state(0)
  let response = $state<
    { text: string; version: number; matches: SearchResult[] | null } | undefined
  >()
  let dialog: HTMLDialogElement
  let input: HTMLInputElement

  const listId = 'search-results'
  const text = $derived(query.trim())
  const settled = $derived(response?.text === text && response.version === refreshVersion ? response : undefined)
  const notesByTitle = $derived(new Map($notes.map((note) => [titleKey(note.title), note])))
  const recent = $derived(recentNotes($notes))
  const results = $derived(text ? (settled?.matches ?? []).map(({ title, snippet }) => {
    const note = notesByTitle.get(titleKey(title))
    return { title, snippet, folder: note?.folder, source: note?.source }
  }) : recent.map(({ title, folder, source }) => ({ title, folder, source, snippet: '' })))
  const activeIndex = $derived(Math.min(selection, results.length - 1))

  onMount(() => {
    dialog.showModal()
    input.focus()
    input.setSelectionRange(input.value.length, input.value.length)
  })

  $effect(() => {
    const requestText = text
    const version = refreshVersion
    response = undefined
    if (!requestText) return
    let current = true
    const finish = (matches: SearchResult[] | null) => {
      if (!current || text !== requestText || refreshVersion !== version) return
      selection = 0
      response = { text: requestText, version, matches }
    }
    const timer = setTimeout(() => {
      void api.search(requestText).then(finish, () => finish(null))
    }, 120)
    return () => {
      current = false
      clearTimeout(timer)
    }
  })

  function optionId(index: number) {
    return `${listId}-${index}`
  }

  function navigate(event: KeyboardEvent) {
    if (event.isComposing) return
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault()
      if (activeIndex < 0) return
      selection = wrapSelection(activeIndex, event.key === 'ArrowDown' ? 1 : -1, results.length)
      document.getElementById(optionId(selection))?.scrollIntoView({ block: 'nearest' })
    } else if (event.key === 'Enter') {
      event.preventDefault()
      const result = results[activeIndex]
      if (result) onSelect(result.title)
    }
  }
</script>

<dialog bind:this={dialog} aria-modal="true" aria-label="Buscar notas"
  oncancel={(event) => { event.preventDefault(); onClose() }}
  onclick={(event) => { if (event.target === dialog) onClose() }}>
  <div class="palette">
    <input bind:this={input} value={query}
      oninput={(event) => { query = event.currentTarget.value; selection = 0 }}
      onkeydown={navigate} placeholder="Buscar notas…" aria-label="Buscar notas"
      role="combobox" aria-expanded="true" aria-controls={listId} aria-autocomplete="list"
      aria-describedby="search-help" aria-activedescendant={activeIndex < 0 ? undefined : optionId(activeIndex)} />
    <p class="help" id="search-help">tag:proyecto · folder:Diario · source:agent</p>
    <ul id={listId} role="listbox" aria-label="Resultados" aria-busy={Boolean(text && !settled)}>
      {#each results as { title, folder, source, snippet }, index (title)}
        <!-- svelte-ignore a11y_click_events_have_key_events (Keyboard selection stays on the combobox via aria-activedescendant.) -->
        <li id={optionId(index)} role="option" aria-selected={activeIndex === index}
          onmouseenter={() => { selection = index }} onclick={() => onSelect(title)}>
          <div class="result-heading">
            <strong>{title}</strong>
            {#if source === 'agent'}<span class="agent">agente</span>{/if}
          </div>
          {#if folder}<div class="detail">{folder}</div>{/if}
          {#if snippet}<div class="detail">{snippet}</div>{/if}
        </li>
      {/each}
    </ul>
    {#if results.length === 0}
      <p class="status" role="status">
        {text && !settled ? 'Buscando…' : settled?.matches === null ? 'No se pudo buscar.' : 'Sin resultados'}
      </p>
    {/if}
  </div>
</dialog>

<style>
  dialog {
    width: min(38rem, calc(100% - 2rem));
    max-height: calc(100dvh - 2rem);
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 0.75rem;
    background: var(--bg-sidebar);
    color: var(--text);
  }
  dialog::backdrop { background: var(--bg); opacity: 0.8; }
  .palette {
    display: flex;
    flex-direction: column;
    max-height: min(34rem, calc(100dvh - 2.25rem));
    padding: 0.85rem;
  }
  input {
    width: 100%;
    padding: 0.55rem 0.65rem;
    border: 1px solid var(--border);
    border-radius: 0.4rem;
    background: var(--bg-input);
  }
  input::placeholder { color: var(--text-muted); opacity: 1; }
  .help, .status, .detail { color: var(--text-muted); font-size: 0.83rem; }
  .help { margin: 0.65rem 0.15rem 0.45rem; }
  .status { margin: 0.65rem; }
  ul { min-height: 0; margin: 0; padding: 0; list-style: none; overflow: auto; }
  li { padding: 0.55rem 0.65rem; border-radius: 0.4rem; cursor: pointer; overflow-wrap: anywhere; }
  li[aria-selected="true"] { background: var(--bg-active); }
  .result-heading { display: flex; align-items: baseline; justify-content: space-between; gap: 0.5rem; }
  .agent { padding: 0.1rem 0.4rem; border-radius: 0.35rem; background: var(--bg-input); color: var(--accent); font-size: 0.75rem; }
  .detail { margin-top: 0.2rem; }
</style>
