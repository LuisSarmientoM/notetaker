import { describe, expect, it } from 'vitest'
import { linkPane, parseSplitView } from './splitView'

describe('split view', () => {
  it('opens ordinary links in the main pane and Cmd/Ctrl-clicks in the right pane', () => {
    expect(linkPane({ metaKey: false, ctrlKey: false })).toBe('main')
    expect(linkPane({ metaKey: true, ctrlKey: false })).toBe('right')
    expect(linkPane({ metaKey: false, ctrlKey: true })).toBe('right')
  })

  it('restores open or closed splits with their last right note', () => {
    expect(parseSplitView('{"open":true,"title":"Ideas"}')).toEqual({ open: true, title: 'Ideas' })
    expect(parseSplitView('{"open":false,"title":"Ideas"}')).toEqual({ open: false, title: 'Ideas' })
    expect(parseSplitView('{"open":true,"title":null}')).toEqual({ open: true, title: null })
  })

  it('defaults to a closed split without a title for missing or malformed data', () => {
    for (const invalid of [null, '{', 'null', '[]', '{}', '{"open":"true","title":"Ideas"}',
      '{"open":true,"title":7}', '{"open":true,"title":""}']) {
      expect(parseSplitView(invalid)).toEqual({ open: false, title: null })
    }
  })
})
