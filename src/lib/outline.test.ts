// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { noteOutline } from './outline'

describe('noteOutline', () => {
  it('lists all six ATX levels, removing only the heading markers', () => {
    const body = [
      '# One', '## Two ##', '### **Three**', '#### Four#', '##### Five', '###### Six',
      '####### Not a heading', '#not-a-heading',
    ].join('\n')

    expect(noteOutline(body)).toEqual([
      { level: 1, text: 'One', line: 1 },
      { level: 2, text: 'Two', line: 2 },
      { level: 3, text: '**Three**', line: 3 },
      { level: 4, text: 'Four#', line: 4 },
      { level: 5, text: 'Five', line: 5 },
      { level: 6, text: 'Six', line: 6 },
    ])
  })

  it('uses the first line of each Setext heading, counting body lines with CRLF', () => {
    const body = ['Intro', '', 'First heading', 'continued', '===', '', 'Second heading', '---',
      '', '# Next heading'].join('\r\n')

    expect(noteOutline(body)).toEqual([
      { level: 1, text: 'First heading\ncontinued', line: 3 },
      { level: 2, text: 'Second heading', line: 7 },
      { level: 1, text: 'Next heading', line: 10 },
    ])
  })

  it('ignores headings inside backtick and tilde fences, even without a closing fence', () => {
    const body = [
      '  ````md', '# Backtick ATX', '~~~', '```', 'Backtick Setext', '===', '  ````',
      '## Visible', '~~~markdown', '# Tilde ATX', 'Tilde Setext', '---', '~~~', '### Visible too',
      '```', '# Unclosed',
    ].join('\n')

    expect(noteOutline(body)).toEqual([
      { level: 2, text: 'Visible', line: 8 },
      { level: 3, text: 'Visible too', line: 14 },
    ])
  })

  it('skips empty headings and returns no entries for a body without headings', () => {
    expect(noteOutline('#\n  ##   \n### ###\n\n---\n\nOrdinary text')).toEqual([])
    expect(noteOutline('')).toEqual([])
  })
})
