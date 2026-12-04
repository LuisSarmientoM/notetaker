export function extensionFor(mime: string): string | null {
  switch (mime) {
    case 'image/png': return 'png'
    case 'image/jpeg': return 'jpg'
    case 'image/gif': return 'gif'
    case 'image/webp': return 'webp'
    default: return null
  }
}

function pathParts(path: string) {
  return path.split('/').filter(Boolean)
}

export function relativeAttachmentPath(noteFolder: string, vaultRelativePath: string): string {
  const folder = pathParts(noteFolder)
  const attachment = pathParts(vaultRelativePath)
  let shared = 0
  while (shared < folder.length && folder[shared] === attachment[shared]) shared += 1
  return '../'.repeat(folder.length - shared) + attachment.slice(shared).map((part) =>
    encodeURIComponent(part).replace(/\(/g, '%28').replace(/\)/g, '%29'),
  ).join('/')
}

export function resolveImageSrc(src: string, vaultRoot: string, noteFolder: string): string | null {
  const path = src.trim().split(/[?#]/, 1)[0]
  if (!path || /^[\\/]|^[a-z][a-z\d+.-]*:/i.test(path)) return null

  const windows = /^(?:[a-z]:[\\/]|\\\\)/i.test(vaultRoot)
  const parts = pathParts(noteFolder)
  try {
    for (const encoded of pathParts(path)) {
      const part = decodeURIComponent(encoded)
      if (/[\\/\x00-\x1f\x7f]/.test(part)) return null
      if (part === '.') continue
      if (part === '..') {
        if (!parts.length) return null
        parts.pop()
      } else {
        // Windows can reinterpret trailing dots/spaces and colons as path syntax.
        if (windows && (part.includes(':') || /[. ]$/.test(part))) return null
        parts.push(part)
      }
    }
  } catch {
    return null // Malformed URL encoding.
  }

  const separator = windows ? '\\' : '/'
  const root = vaultRoot.replace(windows ? /[\\/]+$/ : /\/+$/, '')
  return parts.length ? `${root}${separator}${parts.join(separator)}` : null
}
