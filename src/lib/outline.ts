import MarkdownIt from 'markdown-it'

export type OutlineHeading = { level: number; text: string; line: number }

const markdownParser = new MarkdownIt()

export function noteOutline(markdown: string): OutlineHeading[] {
  const tokens = markdownParser.parse(markdown, {})
  const headings: OutlineHeading[] = []
  for (const [index, token] of tokens.entries()) {
    if (token.type !== 'heading_open' || !token.map) continue
    const text = tokens[index + 1]?.content.trim()
    if (text) headings.push({ level: Number(token.tag.slice(1)), text, line: token.map[0] + 1 })
  }
  return headings
}

function sectionIndex(headings: readonly OutlineHeading[], section: string) {
  const key = section.trim().toLowerCase()
  return headings.findIndex(({ text }) => text.toLowerCase() === key)
}

export function findSection(markdown: string, section: string) {
  const headings = noteOutline(markdown)
  return headings[sectionIndex(headings, section)]
}

export function sectionMarkdown(markdown: string, section: string) {
  const headings = noteOutline(markdown)
  const index = sectionIndex(headings, section)
  if (index < 0) return
  const heading = headings[index]
  const end = headings.slice(index + 1).find(({ level }) => level <= heading.level)
  const lines = markdown.match(/[^\r\n]*(?:\r\n|[\r\n]|$)/gu) ?? []
  return lines.slice(heading.line - 1, end && end.line - 1).join('')
}
