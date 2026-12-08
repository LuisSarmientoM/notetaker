import { convertFileSrc } from '@tauri-apps/api/core'
import DOMPurify from 'dompurify'
import MarkdownIt from 'markdown-it'
import { resolveImageSrc } from './attachments'
import { highlightCodeHtml } from './codeHighlight'
import { resolveEmbed, type NoteTarget } from './embeds'
import { titleKey } from './stores'

const wikiSource = String.raw`\[\[([^\]\r\n]+)\]\]`
const tagSource = String.raw`#([\p{L}\p{N}_/-]+)`
const wikiAtStart = new RegExp('^!?' + wikiSource, 'u')
const tagAtStart = new RegExp('^' + tagSource, 'u')

export function inlineMarks() {
  return new RegExp('!?' + wikiSource + '|' + tagSource, 'gu')
}

export function parseNoteTarget(source: string): NoteTarget | undefined {
  const hash = source.indexOf('#')
  const title = (hash < 0 ? source : source.slice(0, hash)).trim()
  const section = hash < 0 ? '' : source.slice(hash + 1).trim()
  if (section) return { title, section }
  if (title) return { title }
}

export function startsTag(source: string, index: number) {
  return index === 0 || /\s/u.test(source[index - 1])
}

type RenderContext = {
  titles: ReadonlySet<string>
  vaultRoot: string
  chain: readonly string[]
  headingLine?: number
  // Fold sections and nested list items (the reading view).
  fold?: boolean
  // Image paths in an embed are relative to the embedded note, not its host.
  embedFolders: string[]
}

// Unknown or still-loading languages fall back to markdown-it's escaped plain code.
const md = new MarkdownIt({ html: false, highlight: (code, info) => highlightCodeHtml(code, info) ?? '' })
md.inline.ruler.before('image', 'note_reference', (state, silent) => {
  if (state.src[state.pos] !== '[' && state.src[state.pos] !== '!') return false
  const match = wikiAtStart.exec(state.src.slice(state.pos, state.posMax))
  if (!match || !parseNoteTarget(match[1])) return false

  if (!silent) {
    state.push(match[0].startsWith('!') ? 'note_embed' : 'wiki_link', '', 0).content = match[1].trim()
  }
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

md.renderer.rules.heading_open = (tokens, index, options, env, renderer) => {
  const context = env as RenderContext | undefined
  const token = tokens[index]
  if (context?.chain.length === 1 && token.map && token.map[0] + 1 === context.headingLine) {
    token.attrSet('data-note-heading', String(context.headingLine))
    token.attrSet('tabindex', '-1')
  }
  return renderer.renderToken(tokens, index, options)
}

const escape = md.utils.escapeHtml
function destination(title: string, section?: string) {
  return `data-note-title="${escape(title)}"${section ? ` data-note-section="${escape(section)}"` : ''}`
}

md.renderer.rules.wiki_link = (tokens, index, _options, context) => {
  const env = context as RenderContext
  const source = tokens[index].content
  const target = parseNoteTarget(source)!
  const title = target.title || env.chain.at(-1) || ''
  const style = env.titles.has(titleKey(title)) || !target.title ? 'wiki-link' : 'wiki-link broken'
  return `<a class="${style}" href="#" ${destination(title, target.section)}>[[${escape(source)}]]</a>`
}
md.renderer.rules.note_embed = (tokens, index, _options, context) => {
  const env = context as RenderContext
  const target = parseNoteTarget(tokens[index].content)!
  const result = resolveEmbed(env.vaultRoot, env.chain, target)
  const notice = (text: string) => `<div class="note-embed note-embed-notice">${escape(text)}</div>\n`
  switch (result.kind) {
    case 'circular': return notice('Embebido circular')
    case 'depth': return notice('Límite de embebidos alcanzado')
    case 'loading': return notice(`Cargando nota: ${target.title}`)
    case 'missing': return notice(`Nota no encontrada: ${target.title}`)
    case 'section-missing': return notice(`Sección no encontrada: ${target.section}`)
    case 'ready': {
      const { title, folder } = result.doc
      const folderIndex = env.embedFolders.push(folder) - 1
      const body = md.render(result.content, { ...env, chain: [...env.chain, title] })
      return `<div class="note-embed" data-embed-folder="${folderIndex}">` +
        `<a class="note-embed-header" href="#" ${destination(title, target.section)}>${escape(title)}</a>\n${body}</div>\n`
    }
  }
}
md.renderer.rules.note_tag = (tokens, index) => {
  const tag = escape(tokens[index].content)
  return `<a class="note-tag" href="#" data-note-tag="${tag}">#${tag}</a>`
}

md.core.ruler.after('inline', 'layout_note_references', (state) => {
  function flatten(tokens: typeof state.tokens, inImage = false) {
    let inLink = false
    for (const token of tokens) {
      if (token.type === 'link_open') inLink = true
      if (token.type === 'link_close') inLink = false
      if (token.children) flatten(token.children, inImage || token.type === 'image')
      if (!(inLink || inImage)) continue
      if (token.type === 'wiki_link' || token.type === 'note_embed') {
        token.content = `${token.type === 'note_embed' ? '!' : ''}[[${token.content}]]`
        token.type = 'text'
      } else if (token.type === 'note_tag') {
        token.type = 'text'
        token.content = `#${token.content}`
      }
    }
  }
  flatten(state.tokens)

  // Split paragraphs around top-level embed tokens so their rendered blocks
  // are siblings of surrounding text, rather than invalid children of <p>.
  const tokens: typeof state.tokens = []
  for (let index = 0; index < state.tokens.length; index++) {
    const open = state.tokens[index]
    const inline = state.tokens[index + 1]
    const isEmbed = (token: typeof open) => token.type === 'note_embed' && token.level === 0
    if (open.type !== 'paragraph_open' || !inline?.children?.some(isEmbed)) {
      tokens.push(open)
      continue
    }

    const close = state.tokens[index + 2]
    const segment = (children: typeof state.tokens) => {
      const token = new state.Token('inline', '', 0)
      token.level = inline.level
      token.children = children
      return token
    }
    const text = (children: typeof state.tokens) => {
      if (children.length) tokens.push(open, segment(children), close)
    }
    let start = 0
    for (const [offset, child] of inline.children.entries()) {
      if (!isEmbed(child)) continue
      text(inline.children.slice(start, offset))
      tokens.push(segment([child]))
      start = offset + 1
    }
    text(inline.children.slice(start))
    index += 2
  }
  state.tokens = tokens
})

// Reading view only: wrap each top-level section and each list item with
// nested items in <details open>, so they fold natively.
md.core.ruler.push('fold_reading_view', (state) => {
  const env = state.env as RenderContext
  if (!env.fold || env.chain.length !== 1) return
  const source = state.tokens
  const marker = (type: string) => new state.Token(type, '', 0)
  const before = new Map<number, (typeof source)[number][]>()
  const insert = (index: number, type: string) => before.set(index, [...before.get(index) ?? [], marker(type)])

  const sections: number[] = []
  for (const [index, token] of source.entries()) {
    if (token.type === 'heading_open' && token.level === 0) {
      const level = Number(token.tag.slice(1))
      while (sections.length && sections.at(-1)! >= level) { sections.pop(); insert(index, 'fold_close') }
      insert(index, 'fold_section_open')
      insert(index + 3, 'fold_summary_close')
      sections.push(level)
    } else if (token.type === 'list_item_open') {
      let nested = -1
      let close = index + 1
      for (; close < source.length; close++) {
        const inner = source[close]
        if (inner.type === 'list_item_close' && inner.level === token.level) break
        if (nested < 0 && inner.level === token.level + 1 && /^(bullet|ordered)_list_open$/u.test(inner.type)) nested = close
      }
      if (nested < 0) continue
      insert(index + 1, 'fold_item_open')
      insert(nested, 'fold_summary_close')
      insert(close, 'fold_close')
    }
  }
  const tokens: typeof source = []
  for (const [index, token] of source.entries()) tokens.push(...before.get(index) ?? [], token)
  for (const _ of sections) tokens.push(marker('fold_close'))
  state.tokens = tokens
})
md.renderer.rules.fold_section_open = () => '<details class="fold-section" open><summary>'
md.renderer.rules.fold_item_open = () => '<details class="fold-item" open><summary>'
md.renderer.rules.fold_summary_close = () => '</summary>'
md.renderer.rules.fold_close = () => '</details>'

export function renderNoteMarkdown(
  source: string, titles: ReadonlySet<string>, vaultRoot: string, noteFolder: string, noteTitle: string,
  headingLine?: number, fold = false,
) {
  return renderMarkdown(source, titles, (src, folder) => {
    const path = resolveImageSrc(src, vaultRoot, folder ?? noteFolder)
    return path === null ? null : convertFileSrc(path)
  }, vaultRoot, noteTitle, headingLine, fold)
}

export function renderMarkdown(
  source: string, titles: ReadonlySet<string>, imageUrl: (src: string, folder?: string) => string | null,
  vaultRoot = '', noteTitle = '', headingLine?: number, fold = false,
) {
  const embedFolders: string[] = []
  const safe = DOMPurify.sanitize(md.render(source, { titles, vaultRoot, chain: [noteTitle], embedFolders, headingLine, fold }), {
    USE_PROFILES: { html: true },
    ALLOW_DATA_ATTR: false,
    ADD_ATTR: ['data-note-title', 'data-note-section', 'data-note-tag', 'data-embed-folder', 'data-note-heading'],
    RETURN_DOM_FRAGMENT: true,
  })
  if (!safe) return ''
  // Add only app-generated image URLs after sanitizing; the URI allowlist stays unchanged.
  for (const image of safe.querySelectorAll('img[src]')) {
    const scope = image.closest('[data-embed-folder]')
    const url = imageUrl(image.getAttribute('src') ?? '', scope ? embedFolders[Number(scope.getAttribute('data-embed-folder'))] : undefined)
    if (url !== null) image.setAttribute('src', url)
  }
  for (const scope of safe.querySelectorAll('[data-embed-folder]')) scope.removeAttribute('data-embed-folder')
  const template = document.createElement('template')
  template.content.append(safe)
  return template.innerHTML
}
