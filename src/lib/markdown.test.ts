import { afterEach, expect, it, vi } from 'vitest'
import { renderNoteMarkdown } from './markdown'

const { sanitize } = vi.hoisted(() => ({ sanitize: vi.fn() }))
vi.mock('dompurify', () => ({ default: { sanitize } }))
vi.mock('./embeds', () => ({
  resolveEmbed: (_root: string, chain: string[], { title }: { title: string }) =>
    chain.includes(title) ? { kind: 'circular' }
      : chain.length === 3 ? { kind: 'depth' }
      : title === 'Missing' ? { kind: 'missing' }
      : { kind: 'ready', doc: { title, folder: '' }, content: title === 'A' ? '![[B]]' : '## Included\n\n![[Host]]\n\n![[Depth]]' },
}))

function rendered(source: string) {
  renderNoteMarkdown(source, new Set(['nota', 'host']), '/fixture', '', 'Host')
  expect(sanitize).toHaveBeenCalledOnce()
  return sanitize.mock.calls[0][0] as string
}
afterEach(() => sanitize.mockClear())

it('emits note and section attributes, styles by title only, and keeps ordinary links unchanged', () => {
  const html = rendered('[[Nota#Sección]] [[#Local]] [[Missing#Sección]] [[Nota]]')
  expect(html).toBe('<p><a class="wiki-link" href="#" data-note-title="Nota" data-note-section="Sección">[[Nota#Sección]]</a> ' +
    '<a class="wiki-link" href="#" data-note-title="Host" data-note-section="Local">[[#Local]]</a> ' +
    '<a class="wiki-link broken" href="#" data-note-title="Missing" data-note-section="Sección">[[Missing#Sección]]</a> ' +
    '<a class="wiki-link" href="#" data-note-title="Nota">[[Nota]]</a></p>\n')
})

it('passes nested embeds and notices through sanitization, without confusing them with wiki links or images', () => {
  const html = rendered('![[A]]\n\n![[Missing#Sección]]\n\n`![[literal]]`\n\n![foto](a.png)')
  expect(html).toContain('class="note-embed-header" href="#" data-note-title="A">A</a>')
  expect(html).toContain('data-note-title="B">B</a>')
  expect(html).toContain('<h2>Included</h2>')
  expect(html).toContain('Embebido circular')
  expect(html).toContain('Nota no encontrada: Missing')
  expect(html).not.toContain('data-note-title="Depth"')
  expect(html).toContain('<code>![[literal]]</code>')
  expect(html).toContain('<img src="a.png" alt="foto">')
})

it('separates a mixed paragraph around embed blocks without invalid paragraph nesting', () => {
  const html = rendered('Before ![[A]] after')
  expect(html).toMatch(/^<p>Before <\/p>\n<div class="note-embed"/u)
  expect(html).toMatch(/<\/div>\n<p> after<\/p>\n$/u)
})

it('marks every host heading with its line for reading-pane jumps, but not embedded headings', () => {
  renderNoteMarkdown('# Host\n\n![[B]]\n\n## Target', new Set(), '/fixture', '', 'Host')
  const html = sanitize.mock.calls[0][0] as string
  expect(html).toContain('<h1 data-note-heading="1" tabindex="-1">Host</h1>')
  expect(html).toContain('<h2>Included</h2>')
  expect(html).toContain('<h2 data-note-heading="5" tabindex="-1">Target</h2>')
  expect(sanitize.mock.calls[0][1].ADD_ATTR).toContain('data-note-heading')
})

function folded(source: string) {
  renderNoteMarkdown(source, new Set(), '/fixture', '', 'Host', true)
  const html = sanitize.mock.calls.at(-1)![0] as string
  sanitize.mockClear()
  return html.replace(/\n/gu, '')
}

it('folds each section of the reading view up to the next heading of the same or higher level', () => {
  expect(folded('# A\ntexto\n## B\nmás\n# C\nfin')).toBe(
    '<details class="fold-section" open><summary><h1 data-note-heading="1" tabindex="-1">A</h1></summary><p>texto</p>' +
    '<details class="fold-section" open><summary><h2 data-note-heading="3" tabindex="-1">B</h2></summary><p>más</p></details></details>' +
    '<details class="fold-section" open><summary><h1 data-note-heading="5" tabindex="-1">C</h1></summary><p>fin</p></details>',
  )
})

it('folds list items that have nested items, and leaves flat items alone', () => {
  expect(folded('- uno\n  - a\n  - b\n- dos')).toBe(
    '<ul><li><details class="fold-item" open><summary>uno</summary><ul><li>a</li><li>b</li></ul></details></li>' +
    '<li>dos</li></ul>',
  )
})

it('keeps text before the first heading outside any fold and does not fold without the reading flag', () => {
  expect(folded('intro\n# A\nx')).toBe('<p>intro</p><details class="fold-section" open><summary><h1 data-note-heading="2" tabindex="-1">A</h1></summary><p>x</p></details>')
  expect(rendered('# A\n- uno\n  - a').replace(/\n/gu, '')).toBe('<h1 data-note-heading="1" tabindex="-1">A</h1><ul><li>uno<ul><li>a</li></ul></li></ul>')
})
