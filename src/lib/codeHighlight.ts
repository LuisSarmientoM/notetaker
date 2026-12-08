import { LanguageDescription } from '@codemirror/language'
import { languages } from '@codemirror/language-data'
import { classHighlighter, highlightCode } from '@lezer/highlight'
import { writable } from 'svelte/store'

/** Every language the editor and the renderer know; grammars load on first use. */
export const codeLanguages = languages

/** Bumped whenever a grammar finishes loading, so rendered blocks can redraw. */
export const highlightVersion = writable(0)

const loading = new Map<LanguageDescription, Promise<void>>()

export function findCodeLanguage(info: string) {
  const name = /^\S*/u.exec(info.trim())?.[0]
  if (!name) return null
  return LanguageDescription.matchLanguageName(languages, name, true)
    ?? LanguageDescription.matchFilename(languages, `code.${name}`)
}

export function loadCodeLanguage(info: string): Promise<void> {
  const description = findCodeLanguage(info)
  if (!description || description.support) return Promise.resolve()
  let pending = loading.get(description)
  if (!pending) {
    pending = description.load().then(
      () => highlightVersion.update((version) => version + 1),
      () => undefined,
    )
    loading.set(description, pending)
  }
  return pending
}

function escape(text: string) {
  return text.replace(/&/gu, '&amp;').replace(/</gu, '&lt;').replace(/>/gu, '&gt;').replace(/"/gu, '&quot;')
}

/**
 * The code as HTML with `tok-*` class spans, or null when the language is unknown
 * or still loading (rendering then falls back to plain code and redraws once
 * `highlightVersion` changes).
 */
export function highlightCodeHtml(code: string, info: string): string | null {
  const description = findCodeLanguage(info)
  if (!description) return null
  if (!description.support) {
    void loadCodeLanguage(info)
    return null
  }
  let html = ''
  const tree = description.support.language.parser.parse(code)
  highlightCode(code, tree, classHighlighter,
    (text, classes) => { html += classes ? `<span class="${classes}">${escape(text)}</span>` : escape(text) },
    () => { html += '\n' })
  return html
}
