import { writable } from 'svelte/store'
import type { NoteMeta, NoteSummary, TagSummary } from './api'

export type ActiveNote = {
  title: string
  folder: string
  meta: NoteMeta
  /** Editor body (frontmatter excluded). */
  content: string
  savedContent: string
}

export const activeNote = writable<ActiveNote | null>(null)
export const notes = writable<NoteSummary[]>([])
export const tags = writable<TagSummary[]>([])

export function titleKey(title: string) {
  return title.toLowerCase()
}
