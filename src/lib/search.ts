import type { NoteSummary } from './api'

export function recentNotes(notes: readonly NoteSummary[]): NoteSummary[] {
  return [...notes].sort((a, b) => b.mtime - a.mtime).slice(0, 20)
}

export function wrapSelection(index: number, step: -1 | 1, count: number): number {
  if (count === 0) return -1
  return (index + step + count) % count
}
