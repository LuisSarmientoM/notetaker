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
