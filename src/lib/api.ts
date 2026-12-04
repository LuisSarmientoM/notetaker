import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export type NoteSummary = { title: string; folder: string; mtime: number }
export type SearchResult = { title: string; snippet: string }
export type TagSummary = { tag: string; count: number }
export type VaultChange = { changed: string[]; removed: string[] }

export const api = {
  getVault: () => invoke<string | null>('get_vault'),
  setVault: (path: string) => invoke<void>('set_vault', { path }),
  listNotes: () => invoke<NoteSummary[]>('list_notes'),
  readNote: (title: string) => invoke<string>('read_note', { title }),
  saveNote: (title: string, content: string) => invoke<void>('save_note', { title, content }),
  /** `location` is a title or `folder/Title`; resolves to the created title. */
  createNote: (location: string) => invoke<string>('create_note', { location }),
  /** `newLocation` is a title or `folder/Title`; resolves to the resulting title. */
  renameNote: (old: string, newLocation: string) => invoke<string>('rename_note', { old, new: newLocation }),
  deleteNote: (title: string) => invoke<void>('delete_note', { title }),
  search: (query: string) => invoke<SearchResult[]>('search', { query }),
  listTags: () => invoke<TagSummary[]>('list_tags'),
  notesByTag: (tag: string) => invoke<string[]>('notes_by_tag', { tag }),
  backlinks: (title: string) => invoke<string[]>('backlinks', { title }),
  onVaultChange: (handler: (change: VaultChange) => void) =>
    listen<VaultChange>('vault-changed', ({ payload }) => handler(payload)),
}
