import { get } from 'svelte/store'
import { describe, expect, it, vi } from 'vitest'
import { api } from './api'
import type { NoteDoc } from './api'
import { embedVersion, invalidateEmbeds, resolveEmbed } from './embeds'
import { findSection, sectionMarkdown } from './outline'

const body = 'Intro\n\n## Sección\nTexto\n\n### Hijo\nDetalle\n\n## SECCIÓN\nSegundo\n# Fin'

describe('section references', () => {
  it('uses the first trimmed case-insensitive match, including setext headings', () => {
    expect(findSection(body, '  SECCIÓN ')).toMatchObject({ line: 3 })
    expect(findSection('Introduction\n\nTítulo\n---', 'título')).toMatchObject({ line: 3 })
    expect(findSection(body, 'Ausente')).toBeUndefined()
  })

  it('extracts from the matching heading through child sections but not the next peer or ancestor', () => {
    expect(sectionMarkdown(body, 'sección')).toBe('## Sección\nTexto\n\n### Hijo\nDetalle\n\n')
    expect(sectionMarkdown('## Título\n\nTexto\n\n# Fin', 'Título')).toBe('## Título\n\nTexto\n\n')
    expect(sectionMarkdown(body, 'Ausente')).toBeUndefined()
  })
})

it('loads once per normalized title, serves the section, and reloads on invalidation', async () => {
  const doc = { title: 'Nota', folder: 'Folder', body } as NoteDoc
  const read = vi.spyOn(api, 'readNote').mockResolvedValue(doc)
  try {
    const before = get(embedVersion)
    expect(resolveEmbed('/fixture', ['Host'], { title: 'Nota' })).toEqual({ kind: 'loading' })
    expect(resolveEmbed('/fixture', ['Host'], { title: 'NOTA' })).toEqual({ kind: 'loading' })
    expect(read).toHaveBeenCalledExactlyOnceWith('Nota')
    await Promise.resolve()
    expect(get(embedVersion)).toBe(before + 1)
    expect(resolveEmbed('/fixture', ['Host'], { title: 'nota', section: 'SECCIÓN' })).toEqual({
      kind: 'ready', doc, content: sectionMarkdown(body, 'SECCIÓN'),
    })
    expect(resolveEmbed('/fixture', ['Host'], { title: 'nota', section: 'missing' })).toEqual({ kind: 'section-missing' })
    invalidateEmbeds('/fixture', ['NOTA'])
    expect(resolveEmbed('/fixture', ['Host'], { title: 'Nota' })).toEqual({ kind: 'loading' })
    expect(read).toHaveBeenCalledTimes(2)
  } finally {
    read.mockRestore()
  }
})

it('detects cycles case-insensitively before loading and stops after two embed levels', async () => {
  const read = vi.spyOn(api, 'readNote').mockRejectedValue(new Error('missing'))
  try {
    expect(resolveEmbed('/fixture', ['Host', 'A'], { title: 'HOST' })).toEqual({ kind: 'circular' })
    expect(resolveEmbed('/fixture', ['Host', 'A', 'B'], { title: 'Missing' })).toEqual({ kind: 'depth' })
    expect(read).not.toHaveBeenCalled()
    expect(resolveEmbed('/fixture', ['Host', 'A'], { title: 'Missing' })).toEqual({ kind: 'loading' })
    await Promise.resolve()
    expect(resolveEmbed('/fixture', ['Host', 'A'], { title: 'Missing' })).toEqual({ kind: 'missing' })
  } finally {
    read.mockRestore()
  }
})
