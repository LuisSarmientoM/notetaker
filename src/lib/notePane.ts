import { get, writable } from 'svelte/store'
import type { NoteDoc } from './api'
import type { ActiveNote } from './stores'

type PaneIO = {
  read: (title: string) => Promise<NoteDoc>
  write: (title: string, body: string) => Promise<void>
  onSaved: (title: string) => void
  locked: () => boolean
}

export function createNotePane({ read, write, onSaved, locked }: PaneIO) {
  const note = writable<ActiveNote | null>(null)
  const status = writable({ saving: false, error: '' })
  let saveTimer: ReturnType<typeof setTimeout> | undefined
  let pendingSave: Promise<void> | undefined
  let reloadId = 0
  let reading: number | undefined
  let disposed = false

  function load(doc: NoteDoc | null) {
    note.set(doc && { title: doc.title, folder: doc.folder, meta: doc.meta, content: doc.body, savedContent: doc.body })
  }

  function edit(content: string) {
    const current = get(note)
    if (!current || locked() || content === current.content) return
    note.set({ ...current, content })
    clearTimeout(saveTimer)
    saveTimer = setTimeout(() => { void saveLatest().catch(() => {}) }, 500)
  }

  async function saveLatest() {
    while (pendingSave) await pendingSave
    const current = get(note)
    if (!current || current.content === current.savedContent) {
      status.set({ saving: false, error: '' })
      return
    }
    status.set({ saving: true, error: get(status).error })
    // All callers wait for the write and its bookkeeping before taking a new snapshot.
    pendingSave = (async () => {
      try {
        await write(current.title, current.content)
        const updated = new Date().toISOString()
        note.update((latest) => latest?.title === current.title
          ? { ...latest, savedContent: current.content, meta: { ...latest.meta, updated, updated_by: 'app' } }
          : latest)
        status.set({ saving: false, error: '' })
        onSaved(current.title)
      } catch (problem) {
        status.set({ saving: false, error: problem instanceof Error ? problem.message : String(problem) })
        throw problem
      }
    })()
    try {
      await pendingSave
    } finally {
      pendingSave = undefined
    }
  }

  function flush() {
    clearTimeout(saveTimer)
    return saveLatest()
  }

  async function reload(onFailure: (title: string, problem: unknown, stillCurrent: () => boolean) => Promise<void>) {
    const request = ++reloadId
    const current = get(note)
    if (!current || current.content !== current.savedContent || pendingSave) return
    reading = request
    const stillCurrent = () => !disposed && !locked() && request === reloadId && get(note) === current && !pendingSave
    try {
      const doc = await read(current.title)
      if (stillCurrent() && (doc.body !== current.content || doc.folder !== current.folder
        || doc.meta.source !== current.meta.source || doc.meta.created !== current.meta.created
        || doc.meta.updated !== current.meta.updated || doc.meta.updated_by !== current.meta.updated_by)) {
        load({ ...doc, title: current.title })
      }
    } catch (problem) {
      if (stillCurrent()) await onFailure(current.title, problem, stillCurrent)
    } finally {
      if (reading === request) reading = undefined
    }
  }

  function invalidateRead() {
    const interrupted = reading === reloadId
    reloadId += 1
    return interrupted
  }

  function dispose() {
    disposed = true
    clearTimeout(saveTimer)
  }

  return { note, status, load, edit, flush, reload, invalidateRead, dispose }
}
