<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { get } from 'svelte/store'
  import { open } from '@tauri-apps/plugin-dialog'
  import Sidebar from './components/Sidebar.svelte'
  import ContextMenu from './components/ContextMenu.svelte'
  import SearchPalette from './components/SearchPalette.svelte'
  import TasksPanel from './components/TasksPanel.svelte'
  import RemindersPanel from './components/RemindersPanel.svelte'
  import CalendarPanel from './components/CalendarPanel.svelte'
  import ShortcutsHelp from './components/ShortcutsHelp.svelte'
  import Editor from './components/Editor.svelte'
  import Preview from './components/Preview.svelte'
  import Backlinks from './components/Backlinks.svelte'
  import ConfirmDialog from './components/ConfirmDialog.svelte'
  import MoveDialog from './components/MoveDialog.svelte'
  import NoteTabs from './components/NoteTabs.svelte'
  import OutlinePanel from './components/OutlinePanel.svelte'
  import { api } from './lib/api'
  import type { NoteDoc, TaskHit, VaultChange } from './lib/api'
  import { menuAnchor, pinMenuEntry, type Point } from './lib/contextMenu'
  import { invalidateEmbeds } from './lib/embeds'
  import { parseEditorMode } from './lib/livePreview'
  import type { EditorMode } from './lib/livePreview'
  import { formatShortcut, generalShortcuts, shortcutForEvent, shortcutModifier } from './lib/shortcuts'
  import { notes, tags, titleKey, type ActiveNote } from './lib/stores'
  import { createNotePane } from './lib/notePane'
  import { parseSplitView, type PaneSide, type SplitView } from './lib/splitView'
  import { folderAncestors } from './lib/tree'
  import { addNoteTab, closeNoteTabs, navigateNoteTab, noteTabId, renameNoteTabs } from './lib/noteTabs'
  import type { NoteTab } from './lib/noteTabs'
  import { findSection, noteOutline } from './lib/outline'

  let vault = $state<string | null>(null)
  let loading = $state(true)
  let busy = $state(false)
  let error = $state('')
  const paneIO = {
    read: api.readNote, write: api.saveNote, locked: () => busy,
    onSaved(title: string) {
      if (vault !== null) invalidateEmbeds(vault, [title])
      refresh()
    },
  }
  const mainPane = createNotePane(paneIO)
  let backupNotice = $state('')
  let backingUp = false
  const rightPane = createNotePane(paneIO)
  const { note: activeNote, status: mainStatus } = mainPane
  const { note: rightNote, status: rightStatus } = rightPane
  const splitStorageKey = 'notetaker:split-view'
  let split = $state.raw(readSplit())
  let activePane = $state<PaneSide>('main')
  let rightMode = $state<EditorMode>('preview')
  let rightFocusLine = $state<{ line: number; nonce: number } | null>(null)
  let splitToggleButton = $state<HTMLButtonElement>()
  let rightRegion = $state<HTMLElement>()
  let rightReferences = $state<string[]>([])
  const rightTitle = $derived($rightNote?.title ?? null)
  const mirrored = $derived(sameTitle($activeNote, $rightNote))
  const rightDisplay = $derived(mirrored ? $activeNote : $rightNote)
  const splitLabel = $derived(split.open ? 'Cerrar vista dividida' : generalShortcuts.split.description)
  const rightSaveLabel = $derived($rightStatus.saving ? 'Guardando…'
    : $rightNote?.content !== $rightNote?.savedContent ? 'Sin guardar' : 'Guardado')
  const editorModeKey = 'notetaker:editor-mode'
  let editorMode = $state(readEditorMode())
  const sidebarStorageKey = 'notetaker:sidebar-collapsed'
  let sidebarCollapsed = $state(readSidebarCollapsed())
  let sidebarToggleButton = $state<HTMLButtonElement>()
  const sidebarToggleLabel = $derived(sidebarCollapsed ? 'Mostrar barra lateral' : 'Ocultar barra lateral')
  const outlineStorageKey = 'notetaker:outline-open'
  let outlineOpen = $state(readOutlineOpen())
  let outlineToggleButton = $state<HTMLButtonElement>()
  const outlineToggleLabel = $derived(outlineOpen ? 'Ocultar esquema de la nota' : 'Mostrar esquema de la nota')
  type Overlay = { kind: 'search'; query: string } | { kind: 'tasks' | 'reminders' | 'calendar' | 'help' }
    | { kind: 'move' | 'delete'; title: string }
  let overlay = $state<Overlay | null>(null)
  let overlayReturnFocus: HTMLElement | null = null
  let focusLine = $state<{ line: number; nonce: number } | null>(null)
  let focusNonce = 0
  const modifier = shortcutModifier(navigator.platform, navigator.userAgent)
  const helpTitle = `${generalShortcuts.help.description} (${formatShortcut(generalShortcuts.help.key, modifier)})`
  const calendarTitle = `${generalShortcuts.calendar.description} (${formatShortcut(generalShortcuts.calendar.key, modifier)})`
  let creating = $state(false)
  let newTitle = $state('')
  let templates = $state<string[]>([])
  let newTemplate = $state('')
  let newTitleInput = $state<HTMLInputElement>()
  let draftTitle = $state('')
  let titleInput = $state<HTMLInputElement>()
  let refreshVersion = $state(0)
  let pinsVersion = $state(0)
  let pinResult = $state.raw<{ path: string; titles: string[] }>()
  const pinnedTitles = $derived(pinResult && pinResult.path === vault ? pinResult.titles : [])
  const pinnedKeys = $derived(new Set(pinnedTitles.map(titleKey)))
  let noteMenu = $state.raw<{ title: string; anchor: Point; trigger: HTMLButtonElement } | null>(null)
  let references = $state<string[]>([])
  let openTabs = $state<NoteTab[]>([])
  let activeTabId = $state<number | null>(null)
  let nextTabId = 0

  const activeTitle = $derived($activeNote?.title ?? null)
  const outline = $derived($activeNote ? noteOutline($activeNote.content) : [])
  const knownTitles = $derived(new Set($notes.map(({ title }) => titleKey(title))))
  const dirty = $derived($activeNote !== null && $activeNote.content !== $activeNote.savedContent)
  const saveState = $derived($mainStatus.saving ? 'saving' : dirty ? 'dirty' : 'saved')
  const saveLabel = $derived({ saving: 'Guardando…', dirty: 'Sin guardar', saved: 'Guardado' }[saveState])
  const metaDate = new Intl.DateTimeFormat('es', { dateStyle: 'medium', timeStyle: 'short' })
  const metaLine = $derived.by(() => {
    if (!$activeNote) return ''
    const { folder, meta } = $activeNote
    return [
      folder,
      meta.created && datedMeta('Creada', meta.source, meta.created),
      meta.updated && datedMeta('Editada', meta.updated_by, meta.updated),
    ].filter(Boolean).join(' · ')
  })

  let destroyed = false
  let deferredReload = false

  function datedMeta(label: string, author: string | null, date: string) {
    const name = author === 'agent' ? 'agente' : author === 'app' ? 'app' : null
    return `${label}${name ? ` por ${name}` : ''} el ${metaDate.format(new Date(date))}`
  }

  function readEditorMode(): EditorMode {
    try { return parseEditorMode(localStorage.getItem(editorModeKey)) } catch { return 'live' }
  }

  function setEditorMode(next: EditorMode) {
    editorMode = next
    try { localStorage.setItem(editorModeKey, editorMode) } catch { /* Storage is optional. */ }
  }

  function toggleEditorMode() {
    setEditorMode(editorMode === 'preview' ? 'live' : 'preview')
  }

  function readSidebarCollapsed() {
    try { return localStorage.getItem(sidebarStorageKey) === 'true' } catch { return false }
  }

  function setSidebarCollapsed(collapsed: boolean) {
    if (collapsed && document.activeElement?.closest('#notes-sidebar')) sidebarToggleButton?.focus()
    sidebarCollapsed = collapsed
    try { localStorage.setItem(sidebarStorageKey, String(collapsed)) } catch { /* Storage is optional. */ }
  }


  function readSplit(): SplitView {
    try { return parseSplitView(localStorage.getItem(splitStorageKey)) } catch { return { open: false, title: null } }
  }

  function setSplit(value: SplitView) {
    split = value
    try { localStorage.setItem(splitStorageKey, JSON.stringify(value)) } catch { /* Storage is optional. */ }
  }

  function sameTitle(left: ActiveNote | null, right: ActiveNote | null) {
    return !!left && !!right && titleKey(left.title) === titleKey(right.title)
  }

  function snapshot(note: ActiveNote): NoteDoc {
    return { title: note.title, folder: note.folder, meta: note.meta, body: note.content }
  }

  function readOutlineOpen() {
    try { return localStorage.getItem(outlineStorageKey) === 'true' } catch { return false }
  }

  function toggleOutline() {
    if (outlineOpen && document.activeElement?.closest('#note-outline')) outlineToggleButton?.focus()
    outlineOpen = !outlineOpen
    try { localStorage.setItem(outlineStorageKey, String(outlineOpen)) } catch { /* Storage is optional. */ }
  }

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
    const unsubscribers: (() => void)[] = []
    const track = (stop: () => void) => {
      if (destroyed) stop()
      else unsubscribers.push(stop)
    }
    void api.onVaultChange(onVaultChange).then(track).catch(showError)
    void api.onPinsChange(() => { pinsVersion += 1 }).then(track).catch(showError)
    void api.onTabShortcut(tabShortcut).then(track).catch(showError)
    void api.getVault().then(async (path) => {
      if (destroyed) return
      vault = path
      if (path !== null && split.open && split.title !== null) {
        const title = split.title
        await runAction(() => loadRememberedRight(title))
      }
    }).catch(showError).finally(() => { loading = false })
    return () => {
      destroyed = true
      mainPane.dispose()
      rightPane.dispose()
      for (const stop of unsubscribers) stop()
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
    const path = vault
    if (path === null) return
    void refreshVersion
    void pinsVersion
    let current = true
    void api.listPins().then((titles) => { if (current) pinResult = { path, titles } })
      .catch((problem) => {
        if (current) {
          pinResult = { path, titles: [] }
          showError(problem)
        }
      })
    return () => { current = false }
  })

  $effect(() => {
    if (noteMenu && (busy || noteMenu.title !== activeTitle)) noteMenu = null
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

  $effect(() => {
    const title = rightTitle
    if (title === null) return
    void refreshVersion
    let current = true
    void api.backlinks(title).then((titles) => { if (current) rightReferences = titles })
      .catch((problem) => { if (current) showError(problem) })
    return () => { current = false }
  })

  async function runAction(action: () => Promise<void>) {
    if (busy) return
    busy = true
    const interruptedMain = mainPane.invalidateRead()
    const interruptedRight = rightPane.invalidateRead()
    deferredReload ||= interruptedMain || interruptedRight
    error = ''
    try {
      await action()
    } catch (problem) {
      showError(problem)
    } finally {
      busy = false
      if (deferredReload) {
        deferredReload = false
        void reloadPanes()
      }
    }
  }

  async function backupNow() {
    if (backingUp) return
    backingUp = true
    backupNotice = ''
    error = ''
    try {
      backupNotice = `Copia de seguridad creada: ${await api.backupNow()}`
    } catch (problem) {
      showError(`No se pudo crear la copia de seguridad: ${describe(problem)}`)
    } finally {
      backingUp = false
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

  async function flushSave() {
    await mainPane.flush()
    if (get(rightNote)) await rightPane.flush()
  }

  function setRightNote(doc: NoteDoc | null, open = split.open) {
    if (get(rightNote)?.title !== doc?.title) {
      rightReferences = []
      rightFocusLine = null
    }
    rightPane.load(doc)
    setSplit({ open, title: doc?.title ?? null })
  }

  async function loadRememberedRight(title: string) {
    try {
      const main = get(activeNote)
      setRightNote(main && titleKey(title) === titleKey(main.title) ? snapshot(main) : await api.readNote(title))
    } catch (problem) {
      const list = await api.listNotes().catch(() => undefined)
      if (!list || list.some((note) => titleKey(note.title) === titleKey(title))) throw problem
      const main = get(activeNote)
      setRightNote(main ? snapshot(main) : null)
    }
  }

  function toggleSplit() {
    return runAction(async () => {
      if (split.open) {
        await rightPane.flush()
        if (rightRegion?.contains(document.activeElement)) splitToggleButton?.focus()
        activePane = 'main'
        rightPane.load(null)
        rightReferences = []
        rightFocusLine = null
        setSplit({ ...split, open: false })
      } else {
        setSplit({ ...split, open: true })
        rightMode = 'preview'
        const title = split.title ?? get(activeNote)?.title
        if (title) await loadRememberedRight(title)
      }
    })
  }

  function toggleRightMode() {
    rightFocusLine = null
    rightMode = rightMode === 'preview' ? 'live' : 'preview'
  }

  function editRight(content: string) {
    if (!sameTitle(get(activeNote), get(rightNote))) rightPane.edit(content)
  }

  function setActiveTab(id: number | null, doc: NoteDoc | null) {
    const main = get(activeNote)
    // Navigation has already flushed drafts. Retain the latest mirror snapshot after switching away.
    if (main && sameTitle(main, get(rightNote))) rightPane.load(snapshot(main))
    activeTabId = id
    references = []
    focusLine = null
    draftTitle = doc?.title ?? ''
    mainPane.load(doc)
    if (doc && split.open && split.title === null) setRightNote(doc)
  }

  function showInTab(id: number, doc: NoteDoc) {
    openTabs = navigateNoteTab(openTabs, id, doc.title)
    setActiveTab(id, doc)
  }

  function showInCurrentTab(doc: NoteDoc) {
    showInTab(activeTabId ?? openTabs[0]?.id ?? ++nextTabId, doc)
  }

  async function loadTab(tab: NoteTab) {
    if (tab.title === null) setActiveTab(tab.id, null)
    else showInTab(tab.id, await api.readNote(tab.title))
  }

  function isActiveNote(title: string) {
    return activeTitle !== null && titleKey(activeTitle) === titleKey(title)
  }

  function focusTabBar() {
    const id = activeTabId ?? openTabs[0]?.id
    document.getElementById(id === undefined ? 'new-note-tab' : noteTabId('tab', id))?.focus()
  }

  function newTab() {
    return runAction(async () => {
      const id = ++nextTabId
      // Keep the new tab even if an unsaved draft prevents switching to it.
      openTabs = addNoteTab(openTabs, id)
      await flushSave()
      setActiveTab(id, null)
      creating = false
      await tick()
      if (!overlay) focusTabBar()
    })
  }

  function activateTab(id: number) {
    const tab = openTabs.find((tab) => tab.id === id)
    if (!tab || (id === activeTabId && (tab.title === null || get(activeNote)))) return
    return runAction(async () => {
      await flushSave()
      await loadTab(tab)
      creating = false
    })
  }

  // Tabs hold navigation state, so removing one never deletes its file.
  async function removeTabs(ids: number[]) {
    const before = openTabs
    const currentId = activeTabId
    const { remaining, selected } = closeNoteTabs(before, ids, currentId)
    openTabs = remaining
    if (currentId === null || !ids.includes(currentId)) return
    setActiveTab(selected?.id ?? null, null)
    if (!selected) return
    try {
      await loadTab(selected)
    } catch (problem) {
      const current = await api.listNotes().catch(() => undefined)
      if (!current || selected.title === null) throw problem
      const available = new Set(current.map(({ title }) => titleKey(title)))
      if (available.has(titleKey(selected.title))) throw problem
      const missing = before.filter(({ title }) => title !== null && !available.has(titleKey(title)))
      const next = closeNoteTabs(before, [...ids, ...missing.map(({ id }) => id)], currentId)
      openTabs = next.remaining
      setActiveTab(next.selected?.id ?? null, null)
      if (next.selected) await loadTab(next.selected)
    }
  }

  function removeNoteTabs(title: string) {
    return removeTabs(openTabs.filter((tab) => tab.title !== null && titleKey(tab.title) === titleKey(title)).map(({ id }) => id))
  }

  async function closeTab(id: number) {
    if (busy) return
    // Closing an inactive tab must not invalidate a watcher read of the active note.
    if (id !== activeTabId) return removeTabs([id])
    await runAction(async () => {
      await flushSave()
      await removeTabs([id])
    })
    await tick()
    if (!overlay && !openTabs.some((tab) => tab.id === id)) focusTabBar()
  }

  function tabShortcut(action: 'new-tab' | 'close-tab') {
    if (vault === null) return
    if (action === 'new-tab' && !overlay) void newTab()
    if (action === 'close-tab' && activeTabId !== null) void closeTab(activeTabId)
  }

  async function resolveLinkTitle(title: string) {
    // Use a fresh list: a note may have been created since the last refresh.
    const list = await api.listNotes()
    const existing = list.find((note) => titleKey(note.title) === titleKey(title))
    if (existing) return existing.title
    const created = await api.createNote(title)
    if (vault !== null) invalidateEmbeds(vault, [created])
    refresh()
    return created
  }

  function selectNote(target: string | (() => Promise<string>), createMissing = false) {
    if (typeof target === 'string' && isActiveNote(target)) return
    return runAction(async () => {
      await flushSave()
      let title = typeof target === 'string' ? target : await target()
      if (typeof target !== 'string') {
        // The command returns only a title, regardless of whether it created the note.
        if (vault !== null) invalidateEmbeds(vault, [title])
        refresh()
        if (isActiveNote(title)) return
      }
      if (createMissing) title = await resolveLinkTitle(title)
      showInCurrentTab(await api.readNote(title))
      creating = false
    })
  }

  async function followNote(title: string, section: string | undefined, pane: PaneSide, source: PaneSide = 'main') {
    if (busy) return
    const origin = source === 'right' ? get(rightNote) : get(activeNote)
    const target = title || origin?.title
    if (!target) return
    if (pane === 'right') return openRight(target, section, true)
    activePane = 'main'
    if (!isActiveNote(target)) await selectNote(target, true)
    const note = get(activeNote)
    if (!section || !note || titleKey(note.title) !== titleKey(target)) return
    const heading = findSection(note.content, section)
    if (heading) jumpToBodyLine(heading.line)
  }

  function followBacklink(title: string, _section: string | undefined, pane: PaneSide) {
    if (pane === 'right') return openRight(title)
    activePane = 'main'
    return selectNote(title)
  }

  function openRight(target: string, section?: string, createMissing = false) {
    return runAction(async () => {
      const current = get(rightNote)
      if (!current || titleKey(current.title) !== titleKey(target)) {
        await rightPane.flush()
        const main = get(activeNote)
        const doc = main && titleKey(main.title) === titleKey(target)
          ? snapshot(main) : await api.readNote(createMissing ? await resolveLinkTitle(target) : target)
        if (!split.open) rightMode = 'preview'
        setRightNote(doc, true)
      }
      await tick()
      rightRegion?.focus({ preventScroll: true })
      activePane = 'right'
      const note = sameTitle(get(activeNote), get(rightNote)) ? get(activeNote) : get(rightNote)
      if (!note || !section) return
      const heading = findSection(note.content, section)
      if (heading) rightFocusLine = { line: heading.line, nonce: ++focusNonce }
    })
  }

  function clearRightFocusedLine(nonce: number) {
    if (rightFocusLine?.nonce === nonce) rightFocusLine = null
  }

  // Templates always open in their own tab, so the current note stays where it is.
  function openTemplate(title: string) {
    const open = openTabs.find((tab) => tab.title !== null && titleKey(tab.title) === titleKey(title))
    if (open) return activateTab(open.id)
    return runAction(async () => {
      await flushSave()
      const doc = await api.readNote(title)
      showInTab(++nextTabId, doc)
      creating = false
    })
  }

  function openDaily() {
    return selectNote(() => api.openDaily())
  }

  async function openDayFromCalendar(iso: string) {
    await closeOverlay()
    await selectNote(() => api.openDaily(iso))
  }

  async function startNew(folder?: string) {
    if (busy) return
    if (folder) newTitle = `${folder}/`
    else if (!creating) newTitle = ''
    if (!creating) newTemplate = ''
    creating = true
    templates = await api.listTemplates().catch(() => [])
    await tick()
    newTitleInput?.focus()
    if (folder) newTitleInput?.setSelectionRange(newTitle.length, newTitle.length)
  }

  function createNote(event: SubmitEvent) {
    event.preventDefault()
    const title = newTitle
    const template = newTemplate
    void runAction(async () => {
      await flushSave()
      const created = await api.createNote(title, template)
      if (vault !== null) invalidateEmbeds(vault, [created])
      refresh()
      showInCurrentTab(await api.readNote(created))
      creating = false
      if (editorMode === 'preview') setEditorMode('live')
    })
  }

  function renameNote(event: SubmitEvent) {
    event.preventDefault()
    const old = activeTitle
    const title = draftTitle
    if (!old || title === old) return
    void relocateNote(old, title)
  }

  function relocateNote(title: string, destination: string) {
    return runAction(async () => {
      await flushSave()
      const renamed = await api.renameNote(title, destination)
      // Rename can also change the bodies of other notes with links to this one.
      if (vault !== null) invalidateEmbeds(vault)
      openTabs = renameNoteTabs(openTabs, title, renamed)
      refresh()
      const right = get(rightNote)
      const rightTarget = split.title !== null && titleKey(split.title) === titleKey(title) ? renamed : split.title
      if (right) {
        // The backend can rewrite links; don't expose the old snapshot as editable after a rename.
        rightPane.load(null)
        rightReferences = []
        rightFocusLine = null
      }
      if (rightTarget !== split.title) setSplit({ ...split, title: rightTarget })
      const id = activeTabId
      if (id !== null && isActiveNote(title)) {
        setActiveTab(id, null)
        showInTab(id, await api.readNote(renamed))
      }
      if (right && rightTarget !== null) await loadRememberedRight(rightTarget)
    })
  }

  async function focusRename(title: string) {
    if (busy) return
    await selectNote(title)
    await tick()
    if (activeTitle !== null && titleKey(activeTitle) === titleKey(title)) {
      titleInput?.focus()
      titleInput?.select()
    }
  }

  function moveNote(title: string, folder: string) {
    if (busy) return
    void closeOverlay()
    void relocateNote(title, folder ? `${folder}/${title}` : `/${title}`)
  }

  function deleteNote(title: string) {
    if (busy) return
    void closeOverlay()
    void runAction(async () => {
      await flushSave()
      await api.deleteNote(title)
      if (vault !== null) invalidateEmbeds(vault, [title])
      refresh()
      if (split.title !== null && titleKey(split.title) === titleKey(title)) setRightNote(null)
      await removeNoteTabs(title)
    })
  }

  function setPinned(title: string, pinned: boolean) {
    void runAction(async () => {
      await (pinned ? api.pinNote(title) : api.unpinNote(title))
      pinsVersion += 1
    })
  }

  function openNoteMenu(event: MouseEvent | KeyboardEvent) {
    const trigger = event.currentTarget
    if (!activeTitle || busy || !(trigger instanceof HTMLButtonElement)) return
    const { left, bottom } = trigger.getBoundingClientRect()
    const anchor = event.type === 'click' ? { x: left, y: bottom } : menuAnchor(event, trigger)
    if (!anchor) return
    event.preventDefault()
    noteMenu = { title: activeTitle, anchor, trigger }
  }

  function suppressContextMenu(event: MouseEvent) {
    if (event.target instanceof Element && event.target.closest('input:not([type="checkbox"]), textarea')) return
    event.preventDefault()
  }

  function openOverlay(next: Overlay) {
    if (overlay !== null) return
    overlayReturnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
    overlay = next
  }

  function openSearch(query = '') {
    openOverlay({ kind: 'search', query })
  }

  async function closeOverlay() {
    const previousFocus = overlayReturnFocus
    overlayReturnFocus = null
    overlay = null
    await tick()
    if (overlay === null && previousFocus?.isConnected) previousFocus.focus()
  }

  function selectSearchResult(title: string) {
    void closeOverlay()
    void selectNote(title)
  }

  async function toggleTask(task: TaskHit, done: boolean) {
    // Reuse the action lock so dismissing the modal during a write cannot race an editor save.
    let failure: { problem: unknown } | undefined
    await runAction(async () => {
      try {
        await flushSave()
        await api.setTask(task.title, task.line, task.text, done)
        if (vault !== null) invalidateEmbeds(vault, [task.title])
        refresh()
      } catch (problem) {
        failure = { problem }
      }
    })
    if (failure) throw failure.problem
    await reloadPanes()
  }

  async function selectTask(task: TaskHit) {
    await closeOverlay()
    const isTargetActive = () => activeTitle !== null && titleKey(activeTitle) === titleKey(task.title)
    if (!isTargetActive()) await selectNote(task.title)
    if (isTargetActive() && overlay === null) jumpToBodyLine(task.body_line)
  }

  function jumpToBodyLine(line: number) {
    if (editorMode === 'preview') setEditorMode('live')
    focusLine = { line, nonce: ++focusNonce }
  }

  function clearFocusedLine(nonce: number) {
    if (focusLine?.nonce === nonce) focusLine = null
  }

  function onVaultChange({ changed, removed }: VaultChange) {
    if (vault === null) return
    invalidateEmbeds(vault, [...changed, ...removed])
    refresh()
    if (busy) deferredReload = true
    else void reloadPanes()
  }

  function reloadPanes() {
    const main = mainPane.reload((title, problem, stillCurrent) => handleReloadFailure('main', title, problem, stillCurrent))
    if (sameTitle(get(activeNote), get(rightNote))) return main
    return Promise.all([main,
      rightPane.reload((title, problem, stillCurrent) => handleReloadFailure('right', title, problem, stillCurrent)),
    ])
  }

  async function handleReloadFailure(side: PaneSide, title: string, problem: unknown, stillCurrent: () => boolean) {
    // Check the current list rather than trusting an older removal event.
    const list = await api.listNotes().catch(() => undefined)
    if (!stillCurrent()) return
    if (!list || list.some((note) => titleKey(note.title) === titleKey(title))) {
      showError(problem)
      return
    }
    if (side === 'right') {
      setRightNote(null)
    } else {
      await runAction(async () => {
        if (sameTitle(get(activeNote), get(rightNote))) setRightNote(null)
        await removeNoteTabs(title)
        if (get(rightNote)) deferredReload = true
      })
    }
  }

  function shortcuts(event: KeyboardEvent) {
    const action = shortcutForEvent(event)
    if (!action) return
    if (action === 'newTab' || action === 'closeTab') {
      event.preventDefault()
      event.stopPropagation()
      if (!event.repeat) tabShortcut(action === 'newTab' ? 'new-tab' : 'close-tab')
      return
    }
    if (vault === null && action !== 'help' && overlay === null) return
    event.preventDefault()
    event.stopPropagation()
    if (overlay !== null) return
    switch (action) {
      case 'newNote': void startNew(); break
      case 'sidebar': setSidebarCollapsed(!sidebarCollapsed); break
      case 'outline': if (!event.repeat) toggleOutline(); break
      case 'split': if (!event.repeat) void toggleSplit(); break
      case 'search': openSearch(); break
      case 'daily': void openDaily(); break
      case 'tasks': openOverlay({ kind: 'tasks' }); break
      case 'calendar': openOverlay({ kind: 'calendar' }); break
      case 'help': openOverlay({ kind: 'help' }); break
      case 'preview':
        if (!busy) {
          if (split.open && activePane === 'right') {
            if (rightTitle) toggleRightMode()
          } else if (activeTitle) toggleEditorMode()
        }
        break
    }
  }
</script>

<svelte:window onkeydowncapture={shortcuts} oncontextmenucapture={suppressContextMenu} />

{#snippet calendarButton()}
  <button type="button" class="help-button" aria-haspopup="dialog" aria-label="Calendario"
    title={calendarTitle} disabled={busy} onclick={() => openOverlay({ kind: 'calendar' })}>
    <svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <rect x="3.5" y="5" width="17" height="15.5" rx="2.5" /><path d="M3.5 10h17" /><path d="M8 3v4" /><path d="M16 3v4" />
    </svg>
  </button>
{/snippet}

{#snippet shortcutsButton()}
  <button type="button" class="help-button" aria-haspopup="dialog" aria-label="Atajos de teclado"
    title={helpTitle} onclick={() => openOverlay({ kind: 'help' })}>
    <svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <circle cx="12" cy="12" r="9" /><path d="M9.6 9.3a2.5 2.5 0 0 1 4.85.85c0 1.65-2.45 2.2-2.45 3.6" /><path d="M12 17h.01" />
    </svg>
  </button>
{/snippet}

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
  <footer class="shortcuts-bar welcome-shortcuts">{@render shortcutsButton()}</footer>
{:else}
  <div class="workspace" class:sidebar-collapsed={sidebarCollapsed} class:outline-open={outlineOpen}>
    <Sidebar items={$notes} pins={pinnedTitles} {pinnedKeys} {activeTitle} activeFolder={$activeNote?.folder ?? ''} collapsed={sidebarCollapsed}
      {busy} {modifier} onNew={startNew} onDaily={openDaily} onSelect={selectNote} onTemplate={openTemplate} onSearch={openSearch}
      onSetPinned={setPinned}
      onTasks={() => openOverlay({ kind: 'tasks' })} onReminders={() => openOverlay({ kind: 'reminders' })} onBackup={backupNow} onRename={focusRename}
      onMove={(title) => openOverlay({ kind: 'move', title })}
      onDelete={(title) => openOverlay({ kind: 'delete', title })} />
    <main class="reading-pane" class:split-open={split.open}>
      <section class="main-note-pane" aria-label="Panel principal"
        onfocusin={() => { activePane = 'main' }} onpointerdown={() => { activePane = 'main' }}>
        <NoteTabs tabs={openTabs} {activeTabId} {busy} {modifier} onSelect={activateTab} onClose={closeTab} onNew={newTab} />
        <div class="note-controls">
          <button id="collapse-sidebar" type="button" class="link sidebar-toggle" bind:this={sidebarToggleButton}
            onclick={() => setSidebarCollapsed(!sidebarCollapsed)} aria-label={sidebarToggleLabel}
            title={`${sidebarToggleLabel} (${formatShortcut(generalShortcuts.sidebar.key, modifier)})`}
            aria-controls="notes-sidebar" aria-expanded={!sidebarCollapsed}>{sidebarCollapsed ? '»' : '«'}</button>
          {#if split.open && activeTitle}
            <span class="main-pane-title" aria-hidden="true" title={activeTitle}>{activeTitle}</span>
          {/if}
          {#if $activeNote}
            <span class="save-status" data-state={saveState} title={saveLabel}>
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"
                stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                {#if saveState === 'saving'}
                  <path d="M21 12a9 9 0 1 1-3-6.7L21 8" /><path d="M21 3v5h-5" />
                {:else if saveState === 'dirty'}
                  <circle cx="12" cy="12" r="4" fill="currentColor" />
                {:else}
                  <path d="M20 6 9 17l-5-5" />
                {/if}
              </svg>
              <span class="visually-hidden" role="status">{saveLabel}</span>
            </span>
            {#if metaLine}
              <span class="details">
                <button type="button" class="link details-toggle" aria-label="Detalles" aria-describedby="note-meta">
                  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                    <circle cx="12" cy="12" r="9" />
                    <path d="M12 11v6m0-10v2" />
                  </svg>
                </button>
                <span id="note-meta" class="note-meta" role="tooltip">{metaLine}</span>
              </span>
            {/if}
            {@const modeShortcut = formatShortcut(generalShortcuts.preview.key, modifier)}
            {@const modeLabel = editorMode === 'preview' ? 'Editar en vivo' : 'Ver en lectura'}
            <!-- The icon shows the mode the button switches to: a pencil while reading, a sheet while editing. -->
            <button type="button" class="link note-control-icon" aria-label={modeLabel} title={`${modeLabel} (${modeShortcut})`}
              disabled={busy} onclick={toggleEditorMode}>
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"
                stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                {#if editorMode === 'preview'}
                  <path d="M12 20h9" />
                  <path d="M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z" />
                {:else}
                  <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z" />
                  <path d="M14 2v6h6M8 13h8M8 17h5" />
                {/if}
              </svg>
            </button>
            <button type="button" class="link note-control-icon" aria-label="Acciones de la nota" title="Acciones de la nota"
              aria-haspopup="menu" aria-expanded={noteMenu !== null} aria-disabled={busy}
              onclick={openNoteMenu} oncontextmenu={openNoteMenu} onkeydown={openNoteMenu}>
              <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
                <circle cx="3" cy="8" r="1.25" /><circle cx="8" cy="8" r="1.25" /><circle cx="13" cy="8" r="1.25" />
              </svg>
            </button>
          {/if}
          <button type="button" class="link note-control-icon" bind:this={outlineToggleButton}
            aria-label={outlineToggleLabel} aria-expanded={outlineOpen} aria-controls={outlineOpen ? 'note-outline' : undefined}
            title={`${outlineToggleLabel} (${formatShortcut(generalShortcuts.outline.key, modifier)})`} onclick={toggleOutline}>
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"
              stroke-linecap="round" aria-hidden="true">
              <path d="M4 6h16M8 12h12M12 18h8" />
            </svg>
          </button>
          <button type="button" class="link note-control-icon" bind:this={splitToggleButton} aria-label={splitLabel}
            aria-expanded={split.open} aria-controls={split.open ? 'split-note-pane' : undefined}
            title={`${splitLabel} (${formatShortcut(generalShortcuts.split.key, modifier)})`}
            aria-disabled={busy} onclick={toggleSplit}>
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
              <rect x="3" y="5" width="18" height="14" rx="2" /><path d="M12 5v14" />
            </svg>
          </button>
          {#if split.open && activeTabId !== null && $activeNote}
            <button type="button" class="link" disabled={busy} aria-label="Cerrar nota del panel principal"
              title="Cerrar nota del panel principal" onclick={() => activeTabId !== null && closeTab(activeTabId)}>×</button>
          {/if}
        </div>
        <div class="column">
          {#if error || $mainStatus.error}<p class="error" role="alert">{$mainStatus.error || error}</p>{/if}
          {#if backupNotice}<p class="backup-notice" role="status">{backupNotice}</p>{/if}
          {#if creating}
            <form class="create" onsubmit={createNote}>
              <label for="new-title">Nueva nota</label>
              <div>
                <input id="new-title" bind:this={newTitleInput} bind:value={newTitle} disabled={busy} placeholder="Título o carpeta/Título" />
                {#if templates.length}
                  <select aria-label="Plantilla" bind:value={newTemplate} disabled={busy}>
                    <option value="">Sin plantilla</option>
                    {#each templates as name (name)}<option value={name}>{name}</option>{/each}
                  </select>
                {/if}
                <button class="accent" type="submit" disabled={busy}>Crear</button>
                <button class="link" type="button" onclick={() => { creating = false }} disabled={busy}>Cancelar</button>
              </div>
            </form>
          {/if}
          {#each openTabs as { id } (id)}
            {@const selected = activeTabId === id}
            <div role="tabpanel" id={noteTabId('panel', id)} aria-labelledby={noteTabId('tab', id)} hidden={!selected}>
              {#if $activeNote && selected}
                {#key $activeNote.title}
                  <form onsubmit={renameNote}>
                    <h1 class="visually-hidden">{$activeNote.title}</h1>
                    <input class="title" aria-label="Título de la nota" bind:this={titleInput} bind:value={draftTitle} readonly={busy}
                      title="Para mover la nota, usa carpeta/Título o /Título para la raíz" />
                  </form>
                  {#if editorMode === 'preview'}
                    <Preview content={$activeNote.content} titles={knownTitles} vaultRoot={vault} noteFolder={$activeNote.folder}
                      noteTitle={$activeNote.title} onNote={followNote} onTag={(tag) => openSearch(`t:${tag} `)} onError={showError} />
                  {:else}
                    <Editor content={$activeNote.content} titles={knownTitles} vaultRoot={vault} noteFolder={$activeNote.folder} noteTitle={$activeNote.title}
                      locked={busy} {focusLine} onFocusedLine={clearFocusedLine}
                      onNote={followNote} onEdit={mainPane.edit} onError={showError} />
                  {/if}
                  <Backlinks titles={references} onSelect={followBacklink} />
                {/key}
              {:else if selected && !creating}
                <p class="empty">Selecciona una nota o crea una nueva.</p>
                <button type="button" class="link" disabled={busy} onclick={() => openSearch()}>Buscar nota…</button>
              {/if}
            </div>
          {/each}
          {#if activeTabId === null && !creating}
            <p class="empty">Selecciona una nota o crea una nueva.</p>
          {/if}
        </div>
      </section>
      {#if split.open}
        <section id="split-note-pane" class="right-note-pane" aria-label="Panel secundario" tabindex="-1" bind:this={rightRegion}
          onfocusin={() => { activePane = 'right' }} onpointerdown={() => { activePane = 'right' }}>
          <header class="right-header">
            <h2>{rightDisplay?.title ?? 'Panel secundario'}</h2>
            {#if rightDisplay}
              <span class="right-status" role="status">{mirrored ? 'Solo lectura' : rightSaveLabel}</span>
              <button type="button" class="link" disabled={busy} onclick={toggleRightMode}>
                {rightMode === 'preview' ? 'Vista en vivo' : 'Lectura'}
              </button>
            {/if}
            <button type="button" class="link" aria-disabled={busy} aria-label="Cerrar panel secundario"
              title="Cerrar panel secundario" onclick={toggleSplit}>×</button>
          </header>
          <div class="column">
            {#if $rightStatus.error}<p class="error" role="alert">{$rightStatus.error}</p>{/if}
            {#if rightDisplay}
              {#key rightDisplay.title}
                {@const onNote = (title: string, section: string | undefined, pane: PaneSide) => followNote(title, section, pane, 'right')}
                {#if rightMode === 'preview'}
                  <Preview content={rightDisplay.content} titles={knownTitles} vaultRoot={vault} noteFolder={rightDisplay.folder}
                    noteTitle={rightDisplay.title} focusLine={rightFocusLine} {onNote} onTag={(tag) => openSearch(`t:${tag} `)} onError={showError} />
                {:else}
                  <Editor content={rightDisplay.content} titles={knownTitles} vaultRoot={vault} noteFolder={rightDisplay.folder}
                    noteTitle={rightDisplay.title} locked={busy || mirrored} focusLine={rightFocusLine}
                    onFocusedLine={clearRightFocusedLine} {onNote} onEdit={editRight} onError={showError} />
                {/if}
                <Backlinks titles={rightReferences} onSelect={followBacklink} />
              {/key}
            {:else}
              <p class="empty">Abre un enlace aquí con {modifier}+clic.</p>
            {/if}
          </div>
        </section>
      {/if}
    </main>
    {#if outlineOpen}
      <div id="note-outline" class="outline-pane">
        <OutlinePanel headings={outline} {busy} onSelect={jumpToBodyLine} />
      </div>
    {/if}
    <footer class="shortcuts-bar">{@render calendarButton()}{@render shortcutsButton()}</footer>
  </div>
  {#if noteMenu}
    {@const { title, anchor, trigger } = noteMenu}
    {#key noteMenu}
      <ContextMenu {anchor} label={`Acciones de ${title}`} entries={[pinMenuEntry(title, pinnedKeys.has(titleKey(title)), setPinned)]}
        restoreFocus={() => trigger.focus({ preventScroll: true })} onClose={() => { noteMenu = null }} />
    {/key}
  {/if}
{/if}

{#if overlay?.kind === 'search'}
  <SearchPalette initialQuery={overlay.query} {refreshVersion} onSelect={selectSearchResult} onClose={closeOverlay} />
{:else if overlay?.kind === 'tasks'}
  <TasksPanel {refreshVersion} {busy} onToggle={toggleTask} onSelect={selectTask} onClose={closeOverlay} />
{:else if overlay?.kind === 'reminders'}
  <RemindersPanel {busy} onClose={closeOverlay} />
{:else if overlay?.kind === 'calendar'}
  <CalendarPanel {refreshVersion} {busy} onOpenDay={(iso) => void openDayFromCalendar(iso)} onToggle={toggleTask}
    onSelect={selectTask} onOpenNote={selectSearchResult} onClose={closeOverlay} />
{:else if overlay?.kind === 'help'}
  <ShortcutsHelp {modifier} onClose={closeOverlay} />
{:else if overlay?.kind === 'move'}
  {@const title = overlay.title}
  <MoveDialog {title} folders={[...new Set($notes.flatMap(({ folder }) => folderAncestors(folder)))].sort()}
    onMove={(folder) => moveNote(title, folder)} onClose={closeOverlay} />
{:else if overlay?.kind === 'delete'}
  {@const title = overlay.title}
  <ConfirmDialog {title} onConfirm={() => deleteNote(title)} onClose={closeOverlay} />
{/if}

<style>
  .welcome { min-height: 100dvh; display: grid; place-items: center; text-align: center; padding: 1.5rem 1.5rem 3.5rem; }
  .welcome h1 { margin: 0; font-size: 2.5rem; }
  .welcome p, .empty { color: var(--text-muted); }
  .workspace {
    --sidebar-width: clamp(11rem, 24vw, 17rem);
    --outline-width: clamp(6rem, 22vw, 15rem);
    display: grid; grid-template-columns: var(--sidebar-width) minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr) auto; height: 100dvh;
  }
  .workspace.sidebar-collapsed { grid-template-columns: minmax(0, 1fr); }
  .workspace.outline-open { grid-template-columns: var(--sidebar-width) minmax(0, 1fr) var(--outline-width); }
  .workspace.sidebar-collapsed.outline-open { grid-template-columns: minmax(0, 1fr) var(--outline-width); }
  .reading-pane { grid-area: 1 / 2 / span 2; display: grid; min-width: 0; min-height: 0; grid-template: minmax(0, 1fr) / minmax(0, 1fr); }
  .reading-pane.split-open { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .main-note-pane, .right-note-pane { position: relative; overflow: auto; }
  .right-note-pane { border-inline-start: 1px solid var(--border); }
  .right-header { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem; padding: 0.75rem; border-bottom: 1px solid var(--border); }
  .right-header h2 { flex: 1 0 5rem; min-width: 0; overflow-wrap: anywhere; margin: 0; font-size: 1rem; }
  .right-status { color: var(--text-muted); font-size: 0.8rem; }
  .split-open .column { padding: clamp(0.65rem, 2.5vw, 2rem); }
  .main-pane-title { flex: 1 1 5rem; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  @media (max-width: 899px) {
    .reading-pane.split-open { grid-template: repeat(2, minmax(0, 1fr)) / minmax(0, 1fr); }
    .right-note-pane { border-inline-start: none; border-block-start: 1px solid var(--border); }
  }
  .sidebar-collapsed .reading-pane { grid-area: 1 / 1; }
  .outline-pane { grid-area: 1 / 3 / span 2; display: grid; }
  .sidebar-collapsed .outline-pane { grid-area: 1 / 2 / span 2; }
  .shortcuts-bar { display: flex; gap: 0.25rem; padding: 0.4rem 0.75rem; }
  .workspace .shortcuts-bar {
    grid-area: 2 / 1; border-inline-end: 1px solid var(--border); background: var(--bg-sidebar);
    border-block-start: 1px solid var(--border); padding: 0.5rem 0.75rem;
  }
  .sidebar-collapsed .shortcuts-bar { border: 0; background: var(--bg); }
  .help-button { border-radius: 50%; }
  .welcome-shortcuts { position: fixed; inset-inline-start: 0; inset-block-end: 0; }
  .help-button { display: inline-grid; place-items: center; width: 1.95rem; height: 1.95rem; padding: 0; background: transparent; color: var(--text-muted); }
  .help-button:hover { background: var(--bg-input); color: var(--text); }
  .note-controls {
    display: flex; justify-content: flex-end; flex-wrap: wrap; align-items: center;
    gap: 1.25rem; padding: 1.15rem 1.5rem 0; color: var(--text-muted); font-size: 0.9rem;
  }
  .note-control-icon { display: inline-grid; place-items: center; width: 2rem; height: 2rem; padding: 0; color: var(--text-muted); }
  .sidebar-toggle { margin-inline-end: auto; }
  .details-toggle { display: inline-grid; place-items: center; width: 2rem; height: 2rem; padding: 0; }
  .column { max-width: 720px; margin: 0 auto; padding: clamp(1rem, 4vw, 3rem); box-sizing: content-box; }
  .save-status { display: inline-grid; place-items: center; width: 2rem; height: 2rem; color: var(--text-muted); }
  .save-status[data-state="saved"] { color: var(--accent); }
  .save-status[data-state="dirty"] { color: var(--link-broken); }
  .details { position: relative; display: inline-grid; }
  .note-meta {
    position: absolute; top: calc(100% + 0.35rem); right: 0; z-index: 10; width: max-content; max-width: 22rem;
    padding: 0.45rem 0.65rem; border: 1px solid var(--border); border-radius: 0.4rem;
    background: var(--bg-sidebar); color: var(--text-muted); font-size: 0.82rem; overflow-wrap: anywhere;
    visibility: hidden;
  }
  .details:hover .note-meta, .details:focus-within .note-meta { visibility: visible; }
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
  .create select { padding: 0.35rem 0.4rem; border: 1px solid var(--border); border-radius: 0.4rem; background: var(--bg-input); color: var(--text); }
  .create input { min-width: 0; padding: 0.35rem 0.6rem; border: 1px solid var(--border); border-radius: 0.4rem; background: var(--bg-input); }
  .create input::placeholder { color: var(--text-muted); opacity: 1; }
  .error, .welcome .error { color: var(--error); overflow-wrap: anywhere; }
  .backup-notice { overflow-wrap: anywhere; }
  @media (max-width: 34rem) {
    .workspace { --sidebar-width: max(8rem, 36vw); }
    .note-controls { padding-inline: 0.85rem; gap: 0.5rem; }
  }
</style>
