import { titleKey } from './stores'

export function openNoteTab(tabs: string[], title: string): string[] {
  return tabs.some((tab) => titleKey(tab) === titleKey(title)) ? tabs : [...tabs, title]
}

export function closeNoteTab(tabs: string[], title: string) {
  const index = tabs.findIndex((tab) => titleKey(tab) === titleKey(title))
  if (index === -1) return { remaining: tabs, neighbor: null }
  const remaining = tabs.filter((_, position) => position !== index)
  return { remaining, neighbor: remaining[index] ?? remaining[index - 1] ?? null }
}

export function renameNoteTab(tabs: string[], title: string, next: string): string[] {
  return tabs.map((tab) => titleKey(tab) === titleKey(title) ? next : tab)
}

export function noteTabId(kind: 'tab' | 'panel', title: string): string {
  return `note-${kind}-${encodeURIComponent(titleKey(title))}`
}
