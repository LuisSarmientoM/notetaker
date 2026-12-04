import { describe, expect, it } from 'vitest'
import type { NoteSummary, TagSummary } from './api'
import * as search from './search'

const tags: TagSummary[] = [
  { tag: 'posdata', count: 2 },
  { tag: 'compost', count: 20 },
  { tag: 'Póstgres', count: 12 },
  { tag: 'otra', count: 25 },
]
const notes: NoteSummary[] = [
  'Diario/2026/12', 'Diario/2026/12', 'Diario/2026/11', 'Diario abierto/Sub', '',
].map((folder, n) => ({ title: String(n), folder, source: null, mtime: 0 }))

describe('search filter completion', () => {
  it.each(['t:', 'Tag:', '#', 't:#'])('ranks prefix-only tag suggestions by count for %s', (prefix) => {
    const query = `${prefix}pOS`
    const token = search.filterAtCursor(query, query.length)!
    expect(search.filterSuggestions(token, tags, notes)).toEqual(['Póstgres', 'posdata'])
  })

  it.each(['f:', 'FoLdEr:'])('includes distinct folder paths and ancestors for %s', (prefix) => {
    const query = `${prefix}DíArio`
    const token = search.filterAtCursor(query, query.length)!
    expect(search.filterSuggestions(token, tags, notes)).toEqual([
      'Diario', 'Diario abierto', 'Diario abierto/Sub', 'Diario/2026', 'Diario/2026/11', 'Diario/2026/12',
    ])
    const nested = `${prefix}diario/20`
    expect(search.filterSuggestions(search.filterAtCursor(nested, nested.length)!, tags, notes))
      .toEqual(['Diario/2026', 'Diario/2026/11', 'Diario/2026/12'])
  })

  it.each(['s:', 'SoUrCe:'])('suggests both sources for %s and filters by prefix', (prefix) => {
    expect(search.filterSuggestions(search.filterAtCursor(prefix, prefix.length)!, tags, notes))
      .toEqual(['app', 'agent'])
    const query = `${prefix}ÁG`
    expect(search.filterSuggestions(search.filterAtCursor(query, query.length)!, tags, notes))
      .toEqual(['agent'])
  })

  it('limits suggestions to eight after matching and ranking', () => {
    const others = Array.from({ length: 10 }, (_, count) => ({ tag: `pos${count}`, count }))
    expect(search.filterSuggestions(search.filterAtCursor('t:', 2)!, others, notes))
      .toEqual(['pos9', 'pos8', 'pos7', 'pos6', 'pos5', 'pos4', 'pos3', 'pos2'])
  })

  it('completes the token at the caret without changing surrounding query text', () => {
    const query = 'palabra T:posxyz s:app'
    const token = search.filterAtCursor(query, 'palabra T:pos'.length)!
    expect(search.filterSuggestions(token, tags, notes)).toEqual(['Póstgres', 'posdata'])
    expect(search.applyFilterSuggestion(query, token, 'Póstgres'))
      .toEqual({ query: 'palabra T:Póstgres s:app', cursor: 'palabra T:Póstgres '.length })
  })

  it('quotes folder values with spaces and adds a trailing space', () => {
    const query = 'word f:"diario ab'
    const token = search.filterAtCursor(query, query.length)!
    expect(search.filterSuggestions(token, tags, notes)).toEqual(['Diario abierto', 'Diario abierto/Sub'])
    expect(search.applyFilterSuggestion(query, token, 'Diario abierto'))
      .toEqual({ query: 'word f:"Diario abierto" ', cursor: 'word f:"Diario abierto" '.length })
  })

  it('replaces a closed quoted token, and removes unneeded quotes', () => {
    const query = 'f:"diario ab" palabra'
    const token = search.filterAtCursor(query, 'f:"dia'.length)!
    expect(search.applyFilterSuggestion(query, token, 'Diario'))
      .toEqual({ query: 'f:Diario palabra', cursor: 'f:Diario '.length })
  })

  it('does not suggest in free text, before a value prefix, or after an accepted token', () => {
    expect(search.filterAtCursor('word', 4)).toBeNull()
    expect(search.filterAtCursor('word "t:po abc"', 10)).toBeNull()
    expect(search.filterAtCursor('folder:Dia', 3)).toBeNull()
    expect(search.filterAtCursor('t:postgres ', 11)).toBeNull()
  })
})

describe('paletteKey', () => {
  const plain = { shiftKey: false, altKey: false, ctrlKey: false, metaKey: false }
  it('moves through filter suggestions while they are shown', () => {
    expect(search.paletteKey({ ...plain, key: 'ArrowDown' }, 3)).toBe('suggestion-next')
    expect(search.paletteKey({ ...plain, key: 'ArrowUp' }, 3)).toBe('suggestion-prev')
    expect(search.paletteKey({ ...plain, key: 'Enter' }, 3)).toBe('suggestion-accept')
    expect(search.paletteKey({ ...plain, key: 'Tab' }, 3)).toBe('suggestion-accept')
  })
  it('keeps the previous result navigation without suggestions', () => {
    expect(search.paletteKey({ ...plain, key: 'ArrowDown' }, 0)).toBe('result-next')
    expect(search.paletteKey({ ...plain, key: 'ArrowUp' }, 0)).toBe('result-prev')
    expect(search.paletteKey({ ...plain, key: 'Enter' }, 0)).toBe('result-open')
    expect(search.paletteKey({ ...plain, key: 'Tab' }, 0)).toBeNull()
  })
  it('ignores modified Tab and unrelated keys', () => {
    expect(search.paletteKey({ ...plain, key: 'Tab', shiftKey: true }, 3)).toBeNull()
    expect(search.paletteKey({ ...plain, key: 'a' }, 3)).toBeNull()
  })
})
