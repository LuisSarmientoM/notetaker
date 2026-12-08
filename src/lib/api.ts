import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export type NoteSummary = { title: string; folder: string; source: string | null; mtime: number }
export type NoteMeta = { source: string | null; created: string | null; updated: string | null; updated_by: string | null }
/** A note as the editor sees it: body without frontmatter, plus metadata. */
export type NoteDoc = { title: string; folder: string; body: string; meta: NoteMeta }
export type SearchResult = { title: string; snippet: string }
/** `line` counts from the start of the file; `body_line` counts from the start of the editor body. */
export type TaskHit = { title: string; folder: string; line: number; body_line: number; done: boolean; text: string; due: string | null; repeat: string | null }
export type RecurringCompletion = { date: string; title: string; text: string }
export type RecurringTasks = { tasks: TaskHit[]; completed: RecurringCompletion[] }
/** `copy` numbers identical lines (same date, time and text) so actions hit the right one. */
export type Reminder = { date: string; time: string; text: string; done: boolean; copy: number }
export type TagSummary = { tag: string; count: number }
export type VaultChange = { changed: string[]; removed: string[] }

export const api = {
  getVault: () => invoke<string | null>('get_vault'),
  setVault: (path: string) => invoke<void>('set_vault', { path }),
  backupNow: () => invoke<string>('backup_now'),
  listNotes: () => invoke<NoteSummary[]>('list_notes'),
  listPins: () => invoke<string[]>('list_pins'),
  pinNote: (title: string) => invoke<void>('pin_note', { title }),
  unpinNote: (title: string) => invoke<void>('unpin_note', { title }),
  reorderPins: (titles: string[]) => invoke<void>('reorder_pins', { titles }),
  readNote: (title: string) => invoke<NoteDoc>('read_note', { title }),
  /** Opens or creates the daily note of `date` (`YYYY-MM-DD`, default today). */
  openDaily: (date?: string) => invoke<string>('open_daily', { date: date ?? null }),
  saveAttachment: (bytes: Uint8Array, ext: string) =>
    invoke<string>('save_attachment', bytes, { headers: { 'x-ext': ext } }),
  /** Saves the body; the backend keeps the frontmatter and stamps the edit. */
  saveNote: (title: string, body: string) => invoke<void>('save_note', { title, body }),
  /** `location` is a title or `folder/Title`; `template` names a note in Plantillas/. */
  createNote: (location: string, template?: string) =>
    invoke<string>('create_note', { location, template: template || null }),
  listTemplates: () => invoke<string[]>('list_templates'),
  /** `newLocation` is a title or `folder/Title`; resolves to the resulting title. */
  renameNote: (old: string, newLocation: string) => invoke<string>('rename_note', { old, new: newLocation }),
  deleteNote: (title: string) => invoke<void>('delete_note', { title }),
  search: (query: string) => invoke<SearchResult[]>('search', { query }),
  listTasks: (query: string) => invoke<TaskHit[]>('list_tasks', { query }),
  /** Done and pending tasks due between `from` and `to` (inclusive `YYYY-MM-DD`). */
  listDatedTasks: (from: string, to: string) => invoke<TaskHit[]>('list_dated_tasks', { from, to }),
  listRecurringTasks: (from: string, to: string) => invoke<RecurringTasks>('list_recurring_tasks', { from, to }),
  setRecurringDone: (date: string, title: string, text: string, done: boolean) =>
    invoke<void>('set_recurring_done', { date, title, text, done }),
  listReminders: (from: string, to: string) => invoke<Reminder[]>('list_reminders', { from, to }),
  addReminder: (date: string, time: string, text: string) => invoke<void>('add_reminder', { date, time, text }),
  removeReminder: ({ date, time, text, copy }: Reminder) => invoke<void>('remove_reminder', { date, time, text, copy }),
  setReminderDone: ({ date, time, text, copy }: Reminder, done: boolean) =>
    invoke<void>('set_reminder_done', { date, time, text, copy, done }),
  /** Reminders from the current minute on, plus earlier ones not done yet. */
  listOpenReminders: () => invoke<Reminder[]>('list_open_reminders'),
  setTask: (title: string, line: number, text: string, done: boolean) =>
    invoke<void>('set_task', { title, line, text, done }),
  listTags: () => invoke<TagSummary[]>('list_tags'),
  notesByTag: (tag: string) => invoke<string[]>('notes_by_tag', { tag }),
  backlinks: (title: string) => invoke<string[]>('backlinks', { title }),
  onVaultChange: (handler: (change: VaultChange) => void) =>
    listen<VaultChange>('vault-changed', ({ payload }) => handler(payload)),
  onPinsChange: (handler: () => void) => listen('pins-changed', handler),
  onTabShortcut: (handler: (action: 'new-tab' | 'close-tab') => void) =>
    listen<'new-tab' | 'close-tab'>('tab-shortcut', ({ payload }) => handler(payload)),
}
