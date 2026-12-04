<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { get } from 'svelte/store'
  import { open } from '@tauri-apps/plugin-dialog'
  import Sidebar from './components/Sidebar.svelte'
  import Editor from './components/Editor.svelte'
  import Preview from './components/Preview.svelte'
  import Backlinks from './components/Backlinks.svelte'
  import { api } from './lib/api'
  import type { NoteDoc, SearchResult } from './lib/api'
  import { activeNote, notes, tags, titleKey } from './lib/stores'

  let vault = $state<string | null>(null)
  let loading = $state(true)
  let busy = $state(false)
  let error = $state('')
  let saveError = $state('')
  let saving = $state(false)
  let preview = $state(false)
  let query = $state('')
  let selectedTag = $state<string | null>(null)
  let searchInput = $state<HTMLInputElement | null>(null)
  let creating = $state(false)
  let newTitle = $state('')
  let newTitleInput = $state<HTMLInputElement>()
  let draftTitle = $state('')
  let refreshVersion = $state(0)
  let matchingSearch = $state<SearchResult[]>([])
  let matchingTag = $state<Set<string> | null>(null)
  let references = $state<string[]>([])

  const activeTitle = $derived($activeNote?.title ?? null)
  const knownTitles = $derived(new Set($notes.map(({ title }) => titleKey(title))))
  const items = $derived((query.trim() ? matchingSearch : $notes)
    .filter(({ title }) => !matchingTag || matchingTag.has(titleKey(title))))
  const dirty = $derived($activeNote !== null && $activeNote.content !== $activeNote.savedContent)

  let destroyed = false
  let saveTimer: ReturnType<typeof setTimeout> | undefined
  let pendingSave: Promise<void> | undefined
  let reloadId = 0
  let editVersion = 0
  let deferredReload = false

  function describe(problem: unknown) {
    return problem instanceof Error ? problem.message : String(problem)
  }

  function showError(problem: unknown) {
    error = describe(problem)
  }

  function refresh() {
    refreshVersion += 1
  }

  onMount(() => {
    let unlisten: (() => void) | undefined
    void api.onVaultChange(onVaultChange).then((stop) => {
      if (destroyed) stop()
      else unlisten = stop
    }).catch(showError)
    void api.getVault().then((path) => {
      if (!destroyed) vault = path
    }).catch(showError).finally(() => { loading = false })
    return () => {
      destroyed = true
      clearTimeout(saveTimer)
      unlisten?.()
    }
  })

  $effect(() => {
    if (vault === null) return
    // Each dependency change invalidates responses from the prior refresh.
    void refreshVersion
    let current = true
    void api.listNotes().then((list) => { if (current) notes.set(list) })
      .catch((problem) => { if (current) showError(problem) })
    void api.listTags().then((list) => { if (current) tags.set(list) })
      .catch((problem) => { if (current) showError(problem) })
    return () => { current = false }
  })

  $effect(() => {
    const text = query.trim()
    if (vault === null || !text) return
    void refreshVersion
    let current = true
    void api.search(text).then((results) => { if (current) matchingSearch = results })
      .catch((problem) => { if (current) showError(problem) })
    return () => { current = false }
  })

  $effect(() => {
    const tag = selectedTag
    if (vault === null || !tag) return
    void refreshVersion
    let current = true
    void api.notesByTag(tag).then((titles) => {
      if (current) matchingTag = new Set(titles.map(titleKey))
    }).catch((problem) => { if (current) showError(problem) })
    return () => { current = false }
  })

  $effect(() => {
    const title = activeTitle
    if (title === null) return
    void refreshVersion
    let current = true
    void api.backlinks(title).then((titles) => { if (current) references = titles })
      .catch((problem) => { if (current) showError(problem) })
    return () => { current = false }
  })

  async function runAction(action: () => Promise<void>) {
    if (busy) return
    busy = true
    reloadId += 1
    error = ''
    try {
      await action()
    } catch (problem) {
      showError(problem)
    } finally {
      busy = false
      if (deferredReload) {
        deferredReload = false
        void reloadActive()
      }
    }
  }

  function chooseVault() {
    return runAction(async () => {
      const path = await open({ directory: true })
      if (path !== null) {
        await api.setVault(path)
        vault = path
      }
    })
  }

  function changeContent(content: string) {
    const note = get(activeNote)
    if (!note || busy || content === note.content) return
    editVersion += 1
    activeNote.set({ ...note, content })
    clearTimeout(saveTimer)
    saveTimer = setTimeout(() => { void saveLatest().catch(() => {}) }, 500)
  }

  async function saveLatest() {
    while (pendingSave) await pendingSave
    const note = get(activeNote)
    if (!note || note.content === note.savedContent) {
      saveError = ''
      return
    }
    const write = api.saveNote(note.title, note.content)
    pendingSave = write
    saving = true
    try {
      await write
      activeNote.update((current) => current?.title === note.title
        ? { ...current, savedContent: note.content }
        : current)
      saveError = ''
      refresh()
    } catch (problem) {
      saveError = describe(problem)
      throw problem
    } finally {
      pendingSave = undefined
      saving = false
    }
  }

  async function flushSave() {
    clearTimeout(saveTimer)
    // saveLatest waits for any in-flight write before taking a fresh snapshot.
    await saveLatest()
  }

  function setActive(doc: NoteDoc) {
    references = []
    draftTitle = doc.title
    activeNote.set({ title: doc.title, folder: doc.folder, meta: doc.meta, content: doc.body, savedContent: doc.body })
  }

  function selectNote(title: string, createMissing = false) {
    if (activeTitle && titleKey(activeTitle) === titleKey(title)) return
    return runAction(async () => {
      await flushSave()
      if (createMissing) {
        // Use a fresh list: a note may have been created since the last refresh.
        const list = await api.listNotes()
        const existing = list.find((note) => titleKey(note.title) === titleKey(title))
        if (existing) title = existing.title
        else {
          title = await api.createNote(title)
          refresh()
        }
      }
      setActive(await api.readNote(title))
      creating = false
    })
  }

  async function startNew() {
    if (busy) return
    if (!creating) newTitle = ''
    creating = true
    await tick()
    newTitleInput?.focus()
  }

  function createNote(event: SubmitEvent) {
    event.preventDefault()
    const title = newTitle
    void runAction(async () => {
      await flushSave()
      const created = await api.createNote(title)
      refresh()
      setActive(await api.readNote(created))
      creating = false
      preview = false
    })
  }

  function renameNote(event: SubmitEvent) {
    event.preventDefault()
    const old = activeTitle
    const title = draftTitle
    if (!old || title === old) return
    void runAction(async () => {
      await flushSave()
      const renamed = await api.renameNote(old, title)
      refresh()
      // The backend may have rewritten references in the renamed note itself.
      setActive(await api.readNote(renamed))
    })
  }

  function filterTag(tag: string | null) {
    if (tag === selectedTag) return
    selectedTag = tag
    matchingTag = tag ? new Set() : null
  }

  function onVaultChange() {
    if (vault === null) return
    refresh()
    if (busy) deferredReload = true
    else void reloadActive()
  }

  async function reloadActive() {
    const request = ++reloadId
    const note = get(activeNote)
    if (!note || note.content !== note.savedContent || pendingSave) return
    const version = editVersion
    const stillCurrent = () => !destroyed && !busy && request === reloadId
      && version === editVersion && get(activeNote) === note && !pendingSave
    try {
      const doc = await api.readNote(note.title)
      if (stillCurrent() && (doc.body !== note.content || doc.meta.updated !== note.meta.updated)) {
        activeNote.set({ ...note, folder: doc.folder, meta: doc.meta, content: doc.body, savedContent: doc.body })
      }
    } catch (problem) {
      if (!stillCurrent()) return
      // Check the current list rather than trusting an older removal event.
      const list = await api.listNotes().catch(() => undefined)
      if (!stillCurrent()) return
      if (list && !list.some(({ title }) => titleKey(title) === titleKey(note.title))) {
        activeNote.set(null)
      } else {
        showError(problem)
      }
    }
  }

  function shortcuts(event: KeyboardEvent) {
    if (vault === null || !(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey) return
    const key = event.key.toLowerCase()
    if (key !== 'n' && key !== 'k' && key !== 'e') return
    event.preventDefault()
    event.stopPropagation()
    if (key === 'n') void startNew()
    else if (key === 'k') searchInput?.focus()
    else if (activeTitle && !busy) preview = !preview
  }
</script>

<svelte:window onkeydowncapture={shortcuts} />

{#if loading || vault === null}
  <main class="welcome">
    <div>
      <h1>Notetaker</h1>
      {#if loading}
        <p>Cargando…</p>
      {:else}
        <p>Elige la carpeta donde guardar tus notas Markdown.</p>
        <button class="accent" type="button" onclick={chooseVault} disabled={busy}>Choose folder</button>
      {/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </div>
  </main>
{:else}
  <div class="workspace">
    <Sidebar {items} tags={$tags} {activeTitle} {selectedTag} bind:query bind:searchInput
      onNew={startNew} onSelect={selectNote} onFilter={filterTag} />
    <main class="reading-pane">
      {#if $activeNote}
        <div class="note-controls">
          <span role="status">{saving ? 'Guardando…' : dirty ? 'Sin guardar' : 'Guardado'}</span>
          <button type="button" class="link" onclick={() => { preview = !preview }} aria-pressed={preview} disabled={busy}>Vista previa</button>
        </div>
      {/if}
      <div class="column">
        {#if error || saveError}<p class="error" role="alert">{saveError || error}</p>{/if}
        {#if creating}
          <form class="create" onsubmit={createNote}>
            <label for="new-title">Nueva nota</label>
            <div>
              <input id="new-title" bind:this={newTitleInput} bind:value={newTitle} disabled={busy} placeholder="Título" />
              <button class="accent" type="submit" disabled={busy}>Crear</button>
              <button class="link" type="button" onclick={() => { creating = false }} disabled={busy}>Cancelar</button>
            </div>
          </form>
        {/if}
        {#if $activeNote}
          {#key $activeNote.title}
            <form onsubmit={renameNote}>
              <h1 class="visually-hidden">{$activeNote.title}</h1>
              <input class="title" aria-label="Título de la nota" bind:value={draftTitle} readonly={busy} />
            </form>
            {#if preview}
              <Preview content={$activeNote.content} titles={knownTitles} onNote={(title) => selectNote(title, true)} onTag={filterTag} onError={showError} />
            {:else}
              <Editor content={$activeNote.content} titles={knownTitles} locked={busy} onEdit={changeContent} />
            {/if}
            <Backlinks titles={references} onSelect={selectNote} />
          {/key}
        {:else if !creating}
          <p class="empty">Selecciona una nota o crea una nueva.</p>
        {/if}
      </div>
    </main>
  </div>
{/if}

<style>
  .welcome { min-height: 100dvh; display: grid; place-items: center; text-align: center; padding: 1.5rem; }
  .welcome h1 { margin: 0; font-size: 2.5rem; }
  .welcome p, .empty { color: var(--text-muted); }
  .workspace { display: grid; grid-template-columns: clamp(11rem, 24vw, 17rem) minmax(0, 1fr); height: 100dvh; }
  .reading-pane { position: relative; overflow: auto; }
  .note-controls {
    display: flex; justify-content: flex-end; flex-wrap: wrap; align-items: center;
    gap: 1.25rem; padding: 1.15rem 1.5rem 0; color: var(--text-muted); font-size: 0.9rem;
  }
  .column { max-width: 720px; margin: 0 auto; padding: clamp(1rem, 4vw, 3rem); box-sizing: content-box; }
  .visually-hidden {
    position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px;
    overflow: hidden; clip-path: inset(50%); white-space: nowrap;
  }
  .title {
    width: 100%; margin-bottom: 1rem; padding: 0; border: 0; background: transparent; font-weight: 650;
    font-size: clamp(1.65rem, 3.7vw, 2.65rem); letter-spacing: -0.025em;
  }
  button { padding: 0.35rem 0.6rem; border: 0; border-radius: 0.4rem; }
  .link { background: transparent; color: var(--link); }
  .link:hover:not(:disabled) { background: var(--bg-input); }
  .accent { background: var(--accent); color: var(--bg-input); font-weight: 650; }
  .accent:disabled { background: var(--bg-input); color: var(--text-muted); }
  .create { margin-bottom: 1.5rem; }
  .create label { display: block; margin-bottom: 0.4rem; color: var(--text-muted); }
  .create > div { display: flex; flex-wrap: wrap; gap: 0.5rem; }
  .create input { min-width: 0; padding: 0.35rem 0.6rem; border: 1px solid var(--border); border-radius: 0.4rem; background: var(--bg-input); }
  .create input::placeholder { color: var(--text-muted); opacity: 1; }
  .error, .welcome .error { color: var(--error); overflow-wrap: anywhere; }
  @media (max-width: 34rem) {
    .workspace { grid-template-columns: minmax(8rem, 36vw) minmax(0, 1fr); }
    .note-controls { padding-inline: 0.85rem; gap: 0.5rem; }
  }
</style>
