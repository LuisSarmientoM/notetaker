<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import { api, type SearchResult } from '../lib/api'
  import { applyFilterSuggestion, filterAtCursor, filterSuggestions, paletteKey, recentNotes, wrapSelection } from '../lib/search'
  import { notes, tags, titleKey } from '../lib/stores'

  let { initialQuery, refreshVersion, onSelect, onClose }: {
    initialQuery: string
    refreshVersion: number
    onSelect: (title: string) => void
    onClose: () => void
  } = $props()

  let query = $state(untrack(() => initialQuery))
  let cursor = $state<number | null>(untrack(() => initialQuery.length))
  let suggestionsDismissed = $state(false)
  let suggestionSelection = $state(0)
  let selection = $state(0)
  let response = $state<
    { text: string; version: number; matches: SearchResult[] | null } | undefined
  >()
  let dialog: HTMLDialogElement
  let input: HTMLInputElement

  const listId = 'search-results'
  const suggestionListId = 'search-suggestions'
  const token = $derived(cursor === null || suggestionsDismissed ? null : filterAtCursor(query, cursor))
  const suggestions = $derived(token ? filterSuggestions(token, $tags, $notes) : [])
  const activeSuggestion = $derived(Math.min(suggestionSelection, suggestions.length - 1))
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

  function suggestionId(index: number) {
    return `${suggestionListId}-${index}`
  }

  function syncCursor() {
    const next = input.selectionStart === input.selectionEnd ? input.selectionStart : null
    if (next === cursor) return
    cursor = next
    suggestionsDismissed = false
    suggestionSelection = 0
  }

  function updateQuery() {
    query = input.value
    selection = 0
    suggestionsDismissed = false
    suggestionSelection = 0
    syncCursor()
  }

  async function navigate(event: KeyboardEvent) {
    if (event.isComposing) return
    const action = paletteKey(event, token && activeSuggestion >= 0 ? suggestions.length : 0)
    if (action === null) return
    event.preventDefault()
    if (action === 'suggestion-next' || action === 'suggestion-prev') {
      suggestionSelection = wrapSelection(activeSuggestion, action === 'suggestion-next' ? 1 : -1, suggestions.length)
      document.getElementById(suggestionId(suggestionSelection))?.scrollIntoView({ block: 'nearest' })
    } else if (action === 'suggestion-accept' && token) {
      const completed = applyFilterSuggestion(query, token, suggestions[activeSuggestion])
      query = completed.query
      cursor = completed.cursor
      selection = 0
      suggestionSelection = 0
      await tick()
      input.setSelectionRange(completed.cursor, completed.cursor)
    } else if (action === 'result-next' || action === 'result-prev') {
      if (activeIndex < 0) return
      selection = wrapSelection(activeIndex, action === 'result-next' ? 1 : -1, results.length)
      document.getElementById(optionId(selection))?.scrollIntoView({ block: 'nearest' })
    } else if (action === 'result-open') {
      const result = results[activeIndex]
      if (result) onSelect(result.title)
    }
  }
</script>

<dialog bind:this={dialog} aria-modal="true" aria-label="Buscar notas"
  oncancel={(event) => {
    event.preventDefault()
    if (suggestions.length) suggestionsDismissed = true
    else onClose()
  }}
  onclick={(event) => { if (event.target === dialog) onClose() }}>
  <div class="palette">
    <input bind:this={input} value={query}
      oninput={updateQuery} onselect={syncCursor} onclick={syncCursor} onkeyup={syncCursor}
      onkeydown={navigate} placeholder="Buscar notas…" aria-label="Buscar notas"
      role="combobox" aria-expanded="true" aria-controls={suggestions.length ? `${listId} ${suggestionListId}` : listId} aria-autocomplete="list"
      aria-describedby="search-help"
      aria-activedescendant={suggestions.length && activeSuggestion >= 0 ? suggestionId(activeSuggestion) : activeIndex < 0 ? undefined : optionId(activeIndex)} />
    {#if suggestions.length}
      <ul class="suggestions" id={suggestionListId} role="listbox" aria-label="Sugerencias de filtros">
        {#each suggestions as value, index (value)}
          <!-- svelte-ignore a11y_click_events_have_key_events (Keyboard selection stays on the combobox via aria-activedescendant.) -->
          <li id={suggestionId(index)} role="option" aria-selected={activeSuggestion === index}
            onmouseenter={() => { suggestionSelection = index }}
            onclick={() => { suggestionSelection = index; void navigate(new KeyboardEvent('keydown', { key: 'Tab' })) }}>{value}</li>
        {/each}
      </ul>
    {/if}
    <p class="help" id="search-help">t:proyecto · f:Diario · s:agent · ↑↓ y Enter o Tab completan</p>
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
  .suggestions { flex: 0 0 auto; max-height: min(12rem, 33dvh); margin-top: 0.3rem; }
  .suggestions li { padding: 0.25rem 0.65rem; cursor: default; font-size: 0.83rem; }
  .result-heading { display: flex; align-items: baseline; justify-content: space-between; gap: 0.5rem; }
  .agent { padding: 0.1rem 0.4rem; border-radius: 0.35rem; background: var(--bg-input); color: var(--accent); font-size: 0.75rem; }
  .detail { margin-top: 0.2rem; }
</style>
