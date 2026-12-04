import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export type NoteSummary = { title: string; mtime: number }
export type SearchResult = { title: string; snippet: string }
export type TagSummary = { tag: string; count: number }
export type VaultChange = { changed: string[]; removed: string[] }

export const api = {
  getVault: () => invoke<string | null>('get_vault'),
  setVault: (path: string) => invoke<void>('set_vault', { path }),
  listNotes: () => invoke<NoteSummary[]>('list_notes'),
  readNote: (title: string) => invoke<string>('read_note', { title }),
  saveNote: (title: string, content: string) => invoke<void>('save_note', { title, content }),
  createNote: (title: string) => invoke<void>('create_note', { title }),
  renameNote: (old: string, newTitle: string) => invoke<void>('rename_note', { old, new: newTitle }),
  deleteNote: (title: string) => invoke<void>('delete_note', { title }),
  search: (query: string) => invoke<SearchResult[]>('search', { query }),
  listTags: () => invoke<TagSummary[]>('list_tags'),
  notesByTag: (tag: string) => invoke<string[]>('notes_by_tag', { tag }),
  backlinks: (title: string) => invoke<string[]>('backlinks', { title }),
  onVaultChange: (handler: (change: VaultChange) => void) =>
    listen<VaultChange>('vault-changed', ({ payload }) => handler(payload)),
}
