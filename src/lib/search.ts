import type { NoteSummary, TagSummary } from './api'

export function recentNotes(notes: readonly NoteSummary[]): NoteSummary[] {
  return [...notes].sort((a, b) => b.mtime - a.mtime).slice(0, 20)
}

export function wrapSelection(index: number, step: -1 | 1, count: number): number {
  if (count === 0) return -1
  return (index + step + count) % count
}

type FilterToken = {
  kind: 'tag' | 'folder' | 'source'
  partial: string
  valueStart: number
  end: number
}

// Match the backend's token boundaries: double quotes keep whitespace in a token.
export function filterAtCursor(query: string, cursor: number): FilterToken | null {
  const tokens = /(?:[^\s"]|"[^"]*(?:"|$))+/g
  for (const match of query.matchAll(tokens)) {
    const start = match.index
    const end = start + match[0].length
    if (cursor < start) break
    if (cursor > end) continue

    const prefix = /^(?:(?:tag|t):#?|#|(?:folder|f):|(?:source|s):)/i.exec(match[0])?.[0]
    if (!prefix) return null
    const valueStart = start + prefix.length
    if (cursor < valueStart) return null
    const first = prefix[0].toLowerCase()
    const kind = first === 'f' ? 'folder' : first === 's' ? 'source' : 'tag'
    let partial = query.slice(valueStart, cursor).replaceAll('"', '')
    if (kind === 'folder') partial = partial.replace(/^\/+/, '')
    if (kind === 'tag') partial = partial.replace(/^#/, '')
    return { kind, partial, valueStart, end }
  }
  return null
}

function folderPaths(notes: readonly NoteSummary[]): string[] {
  const paths = new Set<string>()
  for (const note of notes) {
    let folder = note.folder
    while (folder && !paths.has(folder)) {
      paths.add(folder)
      folder = folder.slice(0, Math.max(0, folder.lastIndexOf('/')))
    }
  }
  return [...paths].sort()
}

function filterKey(value: string): string {
  return value.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '')
}

export function filterSuggestions(
  token: FilterToken,
  tags: readonly TagSummary[],
  notes: readonly NoteSummary[],
): string[] {
  const prefix = filterKey(token.partial)
  const matches = (value: string) => filterKey(value).startsWith(prefix)
  if (token.kind === 'tag') {
    return tags.filter(({ tag }) => matches(tag))
      .sort((a, b) => b.count - a.count).slice(0, 8).map(({ tag }) => tag)
  }
  const values = token.kind === 'folder' ? folderPaths(notes) : ['app', 'agent']
  return values.filter(matches).slice(0, 8)
}

export function applyFilterSuggestion(query: string, token: FilterToken, value: string) {
  const replacement = token.kind === 'folder' && /\s/.test(value) ? `"${value}"` : value
  const before = query.slice(0, token.valueStart) + replacement
  const after = query.slice(token.end)
  return { query: before + (after.startsWith(' ') ? after : ' ' + after), cursor: before.length + 1 }
}

export type PaletteKey =
  | 'suggestion-next' | 'suggestion-prev' | 'suggestion-accept'
  | 'result-next' | 'result-prev' | 'result-open'

type KeyLike = Pick<KeyboardEvent, 'key' | 'shiftKey' | 'altKey' | 'ctrlKey' | 'metaKey'>

/** What a key does in the search palette; filter suggestions take the arrows and Enter while shown. */
export function paletteKey(event: KeyLike, suggestionCount: number): PaletteKey | null {
  const modified = event.shiftKey || event.altKey || event.ctrlKey || event.metaKey
  const suggesting = suggestionCount > 0
  if (event.key === 'Tab') return suggesting && !modified ? 'suggestion-accept' : null
  if (event.key === 'ArrowDown') return suggesting ? 'suggestion-next' : 'result-next'
  if (event.key === 'ArrowUp') return suggesting ? 'suggestion-prev' : 'result-prev'
  if (event.key === 'Enter') return suggesting ? 'suggestion-accept' : 'result-open'
  return null
}
