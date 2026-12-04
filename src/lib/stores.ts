import { writable } from 'svelte/store'
import type { NoteSummary, TagSummary } from './api'

export type ActiveNote = {
  title: string
  content: string
  savedContent: string
}

export const activeNote = writable<ActiveNote | null>(null)
export const notes = writable<NoteSummary[]>([])
export const tags = writable<TagSummary[]>([])

export function titleKey(title: string) {
  return title.toLowerCase()
}
