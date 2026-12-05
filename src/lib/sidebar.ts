import type { NoteSummary } from './api'
import { buildNoteTree, folderAncestors } from './tree'

export const templatesFolder = 'Plantillas'

function isTemplateFolder(folder: string): boolean {
  return folder.split('/', 1)[0].toLowerCase() === templatesFolder.toLowerCase()
}

export function buildSidebar(notes: readonly NoteSummary[]) {
  const visibleNotes = notes.filter(({ folder }) => !isTemplateFolder(folder))
  const tree = buildNoteTree(visibleNotes)
  const recent = visibleNotes.sort((a, b) => b.mtime - a.mtime).slice(0, 5)
  return { recent, tree }
}

export function expandNoteAncestors(expanded: Set<string>, folder: string): Set<string> {
  if (isTemplateFolder(folder)) return expanded
  const missing = folderAncestors(folder).filter((path) => !expanded.has(path))
  return missing.length ? new Set([...expanded, ...missing]) : expanded
}

/** Display label for a note inside the folder tree: "JDR - Entrega" in folder "JDR" reads "Entrega". */
export function treeLabel(title: string, folder: string): string {
  const name = folder.slice(folder.lastIndexOf('/') + 1)
  if (!name) return title
  const match = new RegExp(`^${name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\s*[-–—:]\\s*(\\S.*)$`, 'iu').exec(title)
  return match ? match[1] : title
}
