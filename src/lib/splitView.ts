export type PaneSide = 'main' | 'right'
export type NoteLinkHandler = (title: string, section: string | undefined, pane: PaneSide) => void
export type SplitView = { open: boolean; title: string | null }

export function linkPane({ metaKey, ctrlKey }: Pick<MouseEvent, 'metaKey' | 'ctrlKey'>): PaneSide {
  return metaKey || ctrlKey ? 'right' : 'main'
}

export function parseSplitView(raw: string | null): SplitView {
  try {
    const value = raw === null ? null : JSON.parse(raw)
    if (typeof value?.open === 'boolean' &&
        (value.title === null || (typeof value.title === 'string' && value.title.trim()))) {
      return { open: value.open, title: value.title }
    }
  } catch { /* An invalid preference should not block startup. */ }
  return { open: false, title: null }
}
