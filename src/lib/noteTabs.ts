import { titleKey } from './stores'

export type NoteTab = { id: number; title: string | null }

export function addNoteTab(tabs: NoteTab[], id: number): NoteTab[] {
  return [...tabs, { id, title: null }]
}

export function navigateNoteTab(tabs: NoteTab[], id: number, title: string): NoteTab[] {
  return tabs.some((tab) => tab.id === id)
    ? tabs.map((tab) => tab.id === id ? { id, title } : tab)
    : [...tabs, { id, title }]
}

export function closeNoteTabs(tabs: NoteTab[], ids: readonly number[], activeId: number | null) {
  const closed = new Set(ids)
  const remains = (tab: NoteTab) => !closed.has(tab.id)
  const remaining = tabs.filter(remains)
  const index = tabs.findIndex((tab) => tab.id === activeId)
  const selected = index < 0 ? null : remains(tabs[index]) ? tabs[index]
    : tabs.slice(index + 1).find(remains) ?? tabs.slice(0, index).reverse().find(remains) ?? null
  return { remaining, selected }
}

export function renameNoteTabs(tabs: NoteTab[], title: string, next: string): NoteTab[] {
  return tabs.map((tab) => tab.title !== null && titleKey(tab.title) === titleKey(title) ? { ...tab, title: next } : tab)
}

export function noteTabId(kind: 'tab' | 'panel', id: number): string {
  return `note-${kind}-${id}`
}
