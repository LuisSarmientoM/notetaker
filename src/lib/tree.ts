import type { NoteSummary } from './api'

export type TreeNote = Pick<NoteSummary, 'title' | 'folder' | 'source'> & { snippet?: string }

export type NoteBranch = {
  folders: NoteFolder[]
  notes: TreeNote[]
}

export type NoteFolder = NoteBranch & { name: string; path: string; noteCount: number }

const alphabetical = new Intl.Collator('es', { sensitivity: 'accent' }).compare

export function folderAncestors(folder: string): string[] {
  let path = ''
  return folder ? folder.split('/').map((name) => (path = path ? `${path}/${name}` : name)) : []
}

export function buildNoteTree(notes: readonly TreeNote[]): NoteBranch {
  const root: NoteBranch = { folders: [], notes: [] }
  const folders = new Map<string, NoteFolder>()

  for (const note of notes) {
    let branch = root
    for (const path of folderAncestors(note.folder)) {
      let folder = folders.get(path)
      if (!folder) {
        folder = { name: path.slice(path.lastIndexOf('/') + 1), path, folders: [], notes: [], noteCount: 0 }
        folders.set(path, folder)
        branch.folders.push(folder)
      }
      folder.noteCount += 1
      branch = folder
    }
    branch.notes.push(note)
  }

  for (const branch of [root, ...folders.values()]) {
    branch.folders.sort((a, b) => alphabetical(a.name, b.name))
    branch.notes.sort((a, b) => alphabetical(a.title, b.title))
  }
  return root
}
