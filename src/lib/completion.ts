import { inlineMarks, startsTag } from './markdown'

type Trigger = { kind: 'link' | 'tag'; from: number; query: string }
  | { kind: 'section'; title: string; from: number; query: string }

export function completionTrigger(lineText: string, column: number): Trigger | null {
  const before = lineText.slice(0, column)
  const open = before.lastIndexOf('[[')
  if (open > before.lastIndexOf(']]')) {
    const from = open + 2
    const hash = before.indexOf('#', from)
    if (hash >= 0) {
      return { kind: 'section', title: before.slice(from, hash).trim(), from: hash + 1, query: before.slice(hash + 1) }
    }
    return { kind: 'link', from, query: before.slice(from) }
  }

  const hash = before.lastIndexOf('#')
  if (hash < 0 || !startsTag(before, hash)) return null
  const token = before.slice(hash)
  // A bare # starts completion unless it already introduces a Markdown heading.
  if (token === '#') {
    if (/^ {0,3}$/u.test(before.slice(0, hash)) && /^[ \t]/u.test(lineText.slice(column))) return null
  } else if (inlineMarks().exec(token)?.[0] !== token) return null
  return { kind: 'tag', from: hash + 1, query: token.slice(1) }
}

export function linkApply(title: string, textAfterCursor: string) {
  return textAfterCursor.startsWith(']]') ? title : `${title}]]`
}

function fold(text: string) {
  return text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
}

export function rankCompletions<T>(
  items: readonly T[],
  query: string,
  label: (item: T) => string,
  count?: (item: T) => number,
): T[] {
  const needle = fold(query)
  return items
    .map((item) => {
      const name = fold(label(item))
      return { item, name, match: name.indexOf(needle), count: count?.(item) ?? 0 }
    })
    .filter(({ match }) => match >= 0)
    .sort((a, b) => Number(a.match > 0) - Number(b.match > 0) || b.count - a.count || a.name.localeCompare(b.name))
    .map(({ item }) => item)
}
