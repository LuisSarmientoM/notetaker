import type { Reminder } from './api'
import { dayOffset, parseIso } from './calendar'

/** Pending items first, done ones last; each group keeps its order. */
export function orderDayItems<T extends { done: boolean }>(items: readonly T[]): T[] {
  return [...items.filter((item) => !item.done), ...items.filter((item) => item.done)]
}

export type WikiSegment = { text: string; target?: string }

/** Plain text and `[[Note]]` / `[[Note|alias]]` links, in order. */
export function wikiSegments(text: string): WikiSegment[] {
  const segments: WikiSegment[] = []
  let last = 0
  for (const match of text.matchAll(/\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/g)) {
    if (match.index > last) segments.push({ text: text.slice(last, match.index) })
    const target = match[1].trim()
    segments.push({ text: (match[2] ?? match[1]).trim(), target })
    last = match.index + match[0].length
  }
  if (last < text.length) segments.push({ text: text.slice(last) })
  return segments
}

/** `Carpeta › Sub › Nota`. */
export function breadcrumb(folder: string, title: string): string {
  return [...folder.split('/').filter(Boolean), title].join(' › ')
}

export type ReminderGroup = { date: string; label: string; overdue: boolean; reminders: Reminder[] }

function dayName(iso: string, today: string): string {
  const sameYear = iso.slice(0, 4) === today.slice(0, 4)
  return new Intl.DateTimeFormat('es', { weekday: 'long', day: 'numeric', month: 'long', ...(sameYear ? {} : { year: 'numeric' }) })
    .format(parseIso(iso))
}

/** Reminders (already sorted by date and time) grouped by day. */
export function reminderGroups(reminders: readonly Reminder[], today: string): ReminderGroup[] {
  const groups: ReminderGroup[] = []
  for (const reminder of reminders) {
    let group = groups.at(-1)
    if (group?.date !== reminder.date) {
      const overdue = reminder.date < today
      const label = reminder.date === today ? 'Hoy' : reminder.date === dayOffset(today, 1) ? 'Mañana'
        : overdue ? `Vencido · ${dayName(reminder.date, today)}` : dayName(reminder.date, today)
      group = { date: reminder.date, label, overdue, reminders: [] }
      groups.push(group)
    }
    group.reminders.push(reminder)
  }
  return groups
}
