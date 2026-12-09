import { describe, expect, it } from 'vitest'
import { completionTrigger, linkApply, rankCompletions } from './completion'

describe('completionTrigger', () => {
  it.each([
    ['[[', 2, 2, ''],
    ['Texto [[Mi nota]] después', 15, 8, 'Mi nota'],
    ['[[outer [[inner', 15, 10, 'inner'],
    ['[[old]] y [[new', 15, 12, 'new'],
  ])('finds the nearest open link in %j', (line, column, from, query) => {
    expect(completionTrigger(line, column)).toEqual({ kind: 'link', from, query })
  })

  it.each([
    ['[[Nota#', { kind: 'section', title: 'Nota', from: 7, query: '' }],
    ['![[ Nota #Se', { kind: 'section', title: 'Nota', from: 10, query: 'Se' }],
    ['[[#Aquí', { kind: 'section', title: '', from: 3, query: 'Aquí' }],
  ])('completes sections in %j', (line, trigger) => {
    expect(completionTrigger(line, line.length)).toEqual(trigger)
  })

  it.each([
    ['#', 1, 1, ''],
    ['Antes\t#á漢٢_/- después', 13, 7, 'á漢٢_/-'],
    ['#tag!', 4, 1, 'tag'],
    ['Texto # después', 7, 7, ''],
    ['# Heading #', 11, 11, ''],
  ])('finds the tag up to the cursor in %j', (line, column, from, query) => {
    expect(completionTrigger(line, column)).toEqual({ kind: 'tag', from, query })
  })

  it.each([['# ', 1], ['  # Heading', 3], ['# Heading', 2]])('does not treat a heading marker as a tag in %j', (line, column) => {
    expect(completionTrigger(line, column)).toBeNull()
  })

  it.each(['', '[[closed]]', '[[outer [[inner]]', '[single', '# Heading', 'word#tag', '##tag', '#tag.', '#😀'])('does not trigger after %j', (line) => {
    expect(completionTrigger(line, line.length)).toBeNull()
  })
})

describe('linkApply', () => {
  it.each([
    ['', 'Mi nota]]'],
    [' continues', 'Mi nota]]'],
    [']]', 'Mi nota'],
    [']] continues', 'Mi nota'],
    [' ]]', 'Mi nota]]'],
  ])('inserts the title without duplicating an immediate closer in %j', (after, expected) => {
    expect(linkApply('Mi nota', after)).toBe(expected)
  })
})

describe('rankCompletions', () => {
  it('filters by case and accent folded matches, ranking prefixes before alphabetical substrings', () => {
    const titles = ['Mapa Aéreo', 'AÉREO z', 'Café', 'El Aéreo', 'Áereo a']
    expect(rankCompletions(titles, 'aÉre', (title) => title)).toEqual([
      'Áereo a', 'AÉREO z', 'El Aéreo', 'Mapa Aéreo',
    ])
    expect(titles).toEqual(['Mapa Aéreo', 'AÉREO z', 'Café', 'El Aéreo', 'Áereo a'])
  })

  it('lists all titles alphabetically with an empty query', () => {
    expect(rankCompletions(['Zeta', 'Árbol'], '', (title) => title)).toEqual(['Árbol', 'Zeta'])
  })

  it('uses tag count after match quality and before alphabetical order', () => {
    const tags = [
      { tag: 'no-proyecto', count: 50 },
      { tag: 'proyecto-z', count: 3 },
      { tag: 'personal', count: 100 },
      { tag: 'proyecto-a', count: 3 },
      { tag: 'proyecto-m', count: 10 },
    ]
    const rankTags = (query: string) => rankCompletions(tags, query, ({ tag }) => tag, ({ count }) => count).map(({ tag }) => tag)
    expect(rankTags('PROY')).toEqual(['proyecto-m', 'proyecto-a', 'proyecto-z', 'no-proyecto'])
    expect(rankTags('')).toEqual(['personal', 'no-proyecto', 'proyecto-m', 'proyecto-a', 'proyecto-z'])
  })
})
