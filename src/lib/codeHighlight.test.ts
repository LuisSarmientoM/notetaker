import { get } from 'svelte/store'
import { describe, expect, it } from 'vitest'
import { findCodeLanguage, highlightCodeHtml, highlightVersion, loadCodeLanguage } from './codeHighlight'

describe('code block highlighting', () => {
  it('finds languages by name, alias or extension, using only the first word of the info string', () => {
    expect(findCodeLanguage('ts')?.name).toBe('TypeScript')
    expect(findCodeLanguage('Python title="x"')?.name).toBe('Python')
    expect(findCodeLanguage('rs')?.name).toBe('Rust')
    expect(findCodeLanguage('')).toBeNull()
    expect(findCodeLanguage('no-such-language')).toBeNull()
  })

  it('returns null until the language is loaded, then announces it once', async () => {
    const before = get(highlightVersion)
    expect(highlightCodeHtml('x = 1', 'python')).toBeNull()
    expect(highlightCodeHtml('y = 2', 'python')).toBeNull()
    await loadCodeLanguage('python')
    expect(get(highlightVersion)).toBe(before + 1)
    expect(highlightCodeHtml('x = 1', 'python')).toContain('<span class="tok-variableName">x</span>')
  })

  it('wraps tokens in tok-* classes and escapes the source', async () => {
    await loadCodeLanguage('ts')
    const html = highlightCodeHtml('const a = "<b>" // nota', 'ts')
    expect(html).toBe(
      '<span class="tok-keyword">const</span> <span class="tok-variableName tok-definition">a</span> ' +
      '<span class="tok-operator">=</span> <span class="tok-string">&quot;&lt;b&gt;&quot;</span> ' +
      '<span class="tok-comment">// nota</span>',
    )
  })

  it('keeps line breaks and leaves unknown or empty info strings to plain rendering', async () => {
    await loadCodeLanguage('ts')
    expect(highlightCodeHtml('let a\nlet b\n', 'ts')?.split('\n')).toHaveLength(3)
    expect(highlightCodeHtml('plain', '')).toBeNull()
    expect(highlightCodeHtml('plain', 'no-such-language')).toBeNull()
  })
})
