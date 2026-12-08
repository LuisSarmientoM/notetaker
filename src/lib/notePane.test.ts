import { get } from 'svelte/store'
import { describe, expect, it, vi } from 'vitest'
import type { NoteDoc } from './api'
import { createNotePane } from './notePane'

const doc = (title: string, body: string): NoteDoc => ({
  title, body, folder: '', meta: { source: null, created: null, updated: null, updated_by: null },
})
function fixture() {
  const read = vi.fn(async (title: string) => doc(title, 'external'))
  const write = vi.fn(async (_title: string, _body: string) => {})
  const onSaved = vi.fn()
  const pane = () => createNotePane({ read, write, onSaved, locked: () => false })
  return { pane, read, write, onSaved }
}

describe('note pane editing', () => {
  it('keeps two different drafts and flushes each to its own note', async () => {
    const { pane, write, onSaved } = fixture()
    const main = pane()
    const right = pane()
    main.load(doc('Main', 'original'))
    right.load(doc('Right', 'original'))
    main.edit('main draft')
    right.edit('right draft')
    await right.flush()
    expect(write.mock.calls).toEqual([['Right', 'right draft']])
    expect(get(main.note)).toMatchObject({ content: 'main draft', savedContent: 'original' })
    await main.flush()
    expect(write.mock.calls).toEqual([['Right', 'right draft'], ['Main', 'main draft']])
    expect(onSaved.mock.calls).toEqual([['Right'], ['Main']])
  })

  it('takes a fresh snapshot after an in-flight save and keeps a failed draft for retry', async () => {
    const { pane, write } = fixture()
    const right = pane()
    let finish!: () => void
    write.mockImplementationOnce(() => new Promise((resolve) => { finish = resolve }))
    right.load(doc('Right', 'saved'))
    right.edit('first')
    const pending = right.flush()
    right.edit('second')
    const flush = right.flush()
    finish()
    await Promise.all([pending, flush])
    expect(write.mock.calls).toEqual([['Right', 'first'], ['Right', 'second']])
    write.mockRejectedValueOnce(new Error('disk error'))
    right.edit('retry')
    await expect(right.flush()).rejects.toThrow('disk error')
    expect(get(right.note)).toMatchObject({ content: 'retry', savedContent: 'second' })
    expect(get(right.status)).toEqual({ saving: false, error: 'disk error' })
    await right.flush()
    expect(get(right.note)).toMatchObject({ content: 'retry', savedContent: 'retry' })
  })

  it('reports an interrupted watcher read so an unrelated navigation can retry it', async () => {
    const { pane, read } = fixture()
    const main = pane()
    main.load(doc('Main', 'original'))
    let finish!: (doc: NoteDoc) => void
    read.mockImplementationOnce(() => new Promise((resolve) => { finish = resolve }))
    const pending = main.reload(vi.fn())
    expect(main.invalidateRead()).toBe(true)
    finish(doc('Main', 'superseded'))
    await pending
    expect(get(main.note)?.content).toBe('original')
    await main.reload(vi.fn())
    expect(get(main.note)?.content).toBe('external')
    expect(main.invalidateRead()).toBe(false)
  })

  it('reloads clean notes but never overwrites a draft or applies a stale watcher read', async () => {
    const { pane, read } = fixture()
    const right = pane()
    const onMissing = vi.fn()
    right.load(doc('Right', 'original'))
    await right.reload(onMissing)
    expect(get(right.note)).toMatchObject({ content: 'external', savedContent: 'external' })
    let finish!: (doc: NoteDoc) => void
    read.mockImplementationOnce(() => new Promise((resolve) => { finish = resolve }))
    const pending = right.reload(onMissing)
    right.edit('draft')
    finish(doc('Right', 'stale'))
    await pending
    await right.reload(onMissing)
    expect(read.mock.calls).toEqual([['Right'], ['Right']])
    expect(get(right.note)).toMatchObject({ content: 'draft', savedContent: 'external' })
    expect(onMissing).not.toHaveBeenCalled()
    right.dispose()
  })
})
