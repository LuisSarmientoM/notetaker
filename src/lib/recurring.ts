import type { RecurringCompletion, TaskHit } from './api'

export type RecurringOccurrence = { date: string; task: TaskHit; done: boolean }

function parseDate(iso: string): Date | undefined {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(iso)) return
  // UTC here represents date-only arithmetic, independent of local DST.
  const date = new Date(iso + 'T00:00:00Z')
  if (Number.isFinite(date.getTime()) && date.toISOString().slice(0, 10) === iso) return date
}

function matchesRule(rule: string, date: Date): boolean {
  if (rule === 'dia') return true
  if (/^semana:[1-7](,[1-7])*$/.test(rule)) {
    return rule.slice(7).split(',').includes(String(date.getUTCDay() || 7))
  }
  if (/^mes:([1-9]|[12][0-9]|3[01])$/.test(rule)) {
    const last = new Date(date)
    last.setUTCMonth(last.getUTCMonth() + 1, 0)
    return date.getUTCDate() === Math.min(Number(rule.slice(4)), last.getUTCDate())
  }
  return false
}

export function occursOn(rule: string, iso: string): boolean {
  const date = parseDate(iso)
  return date !== undefined && matchesRule(rule, date)
}

const identity = (date: string, title: string, text: string) => JSON.stringify([date, title, text])

/** Inclusive date order, with tasks kept in input order within each day. */
export function expandRecurring(
  tasks: readonly TaskHit[], completed: readonly RecurringCompletion[], from: string, to: string,
): RecurringOccurrence[] {
  const date = parseDate(from)
  const last = parseDate(to)
  if (!date || !last) return []

  const pending = tasks.filter((task) => !task.done && task.repeat)
  const done = new Set(completed.map((entry) => identity(entry.date, entry.title, entry.text)))
  const occurrences: RecurringOccurrence[] = []
  for (; date <= last; date.setUTCDate(date.getUTCDate() + 1)) {
    const iso = date.toISOString().slice(0, 10)
    for (const task of pending) {
      if (task.repeat && matchesRule(task.repeat, date)) {
        occurrences.push({ date: iso, task, done: done.has(identity(iso, task.title, task.text)) })
      }
    }
  }
  return occurrences
}

/** The backend has already confirmed a valid trailing rule. */
export function recurringLabel(text: string): string {
  const marker = [...text.matchAll(/(?:^|\s)@cada(?=\s)/gi)].at(-1)
  return marker ? text.slice(0, marker.index).trimEnd() : text
}
