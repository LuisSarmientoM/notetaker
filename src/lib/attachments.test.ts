import { describe, expect, it } from 'vitest'
import { extensionFor, relativeAttachmentPath, resolveImageSrc } from './attachments'

describe('extensionFor', () => {
  it.each<[string, string | null]>([
    ['image/png', 'png'], ['image/jpeg', 'jpg'], ['image/gif', 'gif'], ['image/webp', 'webp'],
    ['image/svg+xml', null], ['image/jpg', null], ['text/plain', null], ['', null],
  ])('maps %s to %s', (mime, ext) => {
    expect(extensionFor(mime)).toBe(ext)
  })
})

describe('relativeAttachmentPath', () => {
  it.each([
    ['', 'attachments/pasted.png', 'attachments/pasted.png'],
    ['Diario/2026/12', 'attachments/pasted.png', '../../../attachments/pasted.png'],
    ['attachments/inbox', 'attachments/pasted (1)#%.png', '../pasted%20%281%29%23%25.png'],
    ['attachments', 'attachments/pasted.png', 'pasted.png'],
  ])('builds a Markdown-safe relative URL from %s to %s', (folder, path, relative) => {
    expect(relativeAttachmentPath(folder, path)).toBe(relative)
  })
})

describe('resolveImageSrc', () => {
  it.each([
    ['attachments/pasted.png', '/Vault', '', '/Vault/attachments/pasted.png'],
    ['../../../attachments/pasted.png', '/My Vault/', 'Diario/2026/12', '/My Vault/attachments/pasted.png'],
    ['./pasted%20%281%29%23%25.png?rev=1#photo', '/Vault', 'attachments', '/Vault/attachments/pasted (1)#%.png'],
    ['../attachments/pasted.png', 'C:\\My Vault\\', 'Diario', 'C:\\My Vault\\attachments\\pasted.png'],
  ])('resolves %s within the current vault', (src, root, folder, absolute) => {
    expect(resolveImageSrc(src, root, folder)).toBe(absolute)
  })

  it.each([
    'https://example.com/a.png', 'http://example.com/a.png', 'data:image/png;base64,aaaa',
    'asset://localhost/a.png', 'file:///a.png', '//example.com/a.png', '/a.png',
    'C:\\a.png', 'C:/a.png', '\\a.png', '../outside.png', '%2e%2e/outside.png',
    'attachments/%2foutside.png', 'attachments/%5coutside.png', 'attachments/%00.png',
    'attachments/%broken.png', '', '#photo',
  ])('does not resolve %s as a local vault file', (src) => {
    expect(resolveImageSrc(src, '/Vault', '')).toBeNull()
  })

  it('rejects traversal even when the path later re-enters the vault', () => {
    expect(resolveImageSrc('../../Vault/a.png', '/Vault', 'notes')).toBeNull()
  })

  it('rejects Windows path components that may be interpreted differently by the filesystem', () => {
    expect(resolveImageSrc('..%20/outside.png', 'C:\\Vault', '')).toBeNull()
    expect(resolveImageSrc('attachments/a.png:stream', 'C:\\Vault', '')).toBeNull()
  })
})
