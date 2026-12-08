import { convertFileSrc } from '@tauri-apps/api/core'
import DOMPurify from 'dompurify'
import MarkdownIt from 'markdown-it'
import { resolveImageSrc } from './attachments'
import { highlightCodeHtml } from './codeHighlight'
import { titleKey } from './stores'

const wikiSource = String.raw`\[\[([^\]\r\n]+)\]\]`
const tagSource = String.raw`#([\p{L}\p{N}_/-]+)`
const wikiAtStart = new RegExp('^' + wikiSource, 'u')
const tagAtStart = new RegExp('^' + tagSource, 'u')

export function inlineMarks() {
  return new RegExp(wikiSource + '|' + tagSource, 'gu')
}

export function startsTag(source: string, index: number) {
  return index === 0 || /\s/u.test(source[index - 1])
}

// Unknown or still-loading languages fall back to markdown-it's escaped plain code.
const md = new MarkdownIt({ html: false, highlight: (code, info) => highlightCodeHtml(code, info) ?? '' })
md.inline.ruler.before('link', 'wiki_link', (state, silent) => {
  if (state.src[state.pos] !== '[') return false
  const match = wikiAtStart.exec(state.src.slice(state.pos, state.posMax))
  const title = match?.[1].trim()
  if (!match || !title) return false

  if (!silent) state.push('wiki_link', '', 0).content = title
  state.pos += match[0].length
  return true
})
md.inline.ruler.before('link', 'note_tag', (state, silent) => {
  if (state.src[state.pos] !== '#' || !startsTag(state.src, state.pos)) return false
  const match = tagAtStart.exec(state.src.slice(state.pos, state.posMax))
  if (!match) return false

  if (!silent) state.push('note_tag', '', 0).content = match[1]
  state.pos += match[0].length
  return true
})

const escape = md.utils.escapeHtml
md.renderer.rules.wiki_link = (tokens, index, _options, env) => {
  const title = tokens[index].content
  const titles = env?.titles as ReadonlySet<string> | undefined
  const style = titles?.has(titleKey(title)) ? 'wiki-link' : 'wiki-link broken'
  return `<a class="${style}" href="#" data-note-title="${escape(title)}">[[${escape(title)}]]</a>`
}
md.renderer.rules.note_tag = (tokens, index) => {
  const tag = escape(tokens[index].content)
  return `<a class="note-tag" href="#" data-note-tag="${tag}">#${tag}</a>`
}

// Markdown's inline rules skip code already. Do not emit a second anchor inside
// an ordinary Markdown link label (or inside an image's alternative text).
md.core.ruler.after('inline', 'flatten_note_marks_in_links', (state) => {
  function flatten(tokens: typeof state.tokens, inImage = false) {
    let inLink = false
    for (const token of tokens) {
      if (token.type === 'link_open') inLink = true
      if (token.type === 'link_close') inLink = false
      if (token.children) flatten(token.children, inImage || token.type === 'image')
      if (!(inLink || inImage)) continue
      if (token.type === 'wiki_link') {
        token.type = 'text'
        token.content = `[[${token.content}]]`
      } else if (token.type === 'note_tag') {
        token.type = 'text'
        token.content = `#${token.content}`
      }
    }
  }

  flatten(state.tokens)
})

export function renderNoteMarkdown(source: string, titles: ReadonlySet<string>, vaultRoot: string, noteFolder: string) {
  return renderMarkdown(source, titles, (src) => {
    const path = resolveImageSrc(src, vaultRoot, noteFolder)
    return path === null ? null : convertFileSrc(path)
  })
}

export function renderMarkdown(source: string, titles: ReadonlySet<string>, imageUrl: (src: string) => string | null) {
  const safe = DOMPurify.sanitize(md.render(source, { titles }), {
    USE_PROFILES: { html: true },
    ALLOW_DATA_ATTR: false,
    ADD_ATTR: ['data-note-title', 'data-note-tag'],
    RETURN_DOM_FRAGMENT: true,
  })
  if (!safe) return ''
  // Add only app-generated image URLs after sanitizing; the URI allowlist stays unchanged.
  for (const image of safe.querySelectorAll('img[src]')) {
    const url = imageUrl(image.getAttribute('src') ?? '')
    if (url !== null) image.setAttribute('src', url)
  }
  const template = document.createElement('template')
  template.content.append(safe)
  return template.innerHTML
}
