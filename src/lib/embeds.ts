import { writable } from 'svelte/store'
import { api, type NoteDoc } from './api'
import { sectionMarkdown } from './outline'
import { titleKey } from './stores'

export type NoteTarget = { title: string; section?: string }
type CacheEntry = { doc?: NoteDoc | null }
type EmbedResult =
  | { kind: 'circular' | 'depth' | 'loading' | 'missing' | 'section-missing' }
  | { kind: 'ready'; doc: NoteDoc; content: string }

const version = writable(0)
export const embedVersion = { subscribe: version.subscribe }
const vaultCaches = new Map<string, Map<string, CacheEntry>>()

export function invalidateEmbeds(vaultRoot: string, titles?: readonly string[]) {
  const cache = vaultCaches.get(vaultRoot)
  if (!cache) return
  // Clear entries in place, so pending reads can't publish obsolete results.
  let changed = false
  if (!titles) {
    changed = cache.size !== 0
    cache.clear()
    vaultCaches.delete(vaultRoot)
  } else {
    for (const title of titles) changed = cache.delete(titleKey(title)) || changed
  }
  if (changed) version.update((n) => n + 1)
}

export function resolveEmbed(vaultRoot: string, chain: readonly string[], target: NoteTarget): EmbedResult {
  const title = target.title || chain.at(-1) || ''
  if (chain.some((ancestor) => titleKey(ancestor) === titleKey(title))) return { kind: 'circular' }
  // The chain includes the host note, followed by up to two embeds.
  if (chain.length >= 3) return { kind: 'depth' }

  const cache = vaultCaches.get(vaultRoot) ?? new Map<string, CacheEntry>()
  vaultCaches.set(vaultRoot, cache)
  const key = titleKey(title)
  let entry = cache.get(key)
  if (!entry) {
    const pending: CacheEntry = {}
    entry = pending
    cache.set(key, pending)
    const settle = (doc: NoteDoc | null) => {
      if (cache.get(key) !== pending) return
      pending.doc = doc
      version.update((n) => n + 1)
    }
    void api.readNote(title).then(settle, () => settle(null))
  }
  if (entry.doc === undefined) return { kind: 'loading' }
  if (!entry.doc) return { kind: 'missing' }
  const content = target.section ? sectionMarkdown(entry.doc.body, target.section) : entry.doc.body
  return content === undefined ? { kind: 'section-missing' } : { kind: 'ready', doc: entry.doc, content }
}
