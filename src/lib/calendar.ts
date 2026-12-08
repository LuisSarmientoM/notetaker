import type { TaskHit } from './api'

/** One day of the month grid; `inMonth` is false for leading/trailing days. */
export type CalendarCell = { iso: string; day: number; inMonth: boolean }
export type DayTasks = { tasks: TaskHit[]; pending: number }

export const weekdays = ['lu', 'ma', 'mi', 'ju', 'vi', 'sá', 'do']

const pad = (value: number) => String(value).padStart(2, '0')

/** Local `YYYY-MM-DD` (not UTC, so late evenings keep their day). */
export function isoDate(date: Date): string {
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`
}

/** Parses `YYYY-MM-DD` as a local date at noon (safe across DST changes). */
export function parseIso(iso: string): Date {
  const [year, month, day] = iso.split('-').map(Number)
  return new Date(year, month - 1, day, 12)
}

export function dayOffset(iso: string, days: number): string {
  const date = parseIso(iso)
  date.setDate(date.getDate() + days)
  return isoDate(date)
}

/** `month` is 0-based like `Date`. Six Monday-first weeks (42 cells). */
export function monthGrid(year: number, month: number): CalendarCell[] {
  const first = new Date(year, month, 1, 12)
  const lead = (first.getDay() + 6) % 7
  const start = isoDate(new Date(year, month, 1 - lead, 12))
  return Array.from({ length: 42 }, (_, index) => {
    const iso = dayOffset(start, index)
    const date = parseIso(iso)
    return { iso, day: date.getDate(), inMonth: date.getMonth() === month }
  })
}

export function monthTitle(year: number, month: number): string {
  return new Intl.DateTimeFormat('es', { month: 'long', year: 'numeric' }).format(new Date(year, month, 1, 12))
}

export function dayTitle(iso: string): string {
  return new Intl.DateTimeFormat('es', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' }).format(parseIso(iso))
}

function addMonths(iso: string, months: number): string {
  const date = parseIso(iso)
  const target = new Date(date.getFullYear(), date.getMonth() + months, 1, 12)
  const lastDay = new Date(target.getFullYear(), target.getMonth() + 1, 0).getDate()
  target.setDate(Math.min(date.getDate(), lastDay))
  return isoDate(target)
}

/** Cally-style grid keys: arrows by day/week, Home/End to week edges, PageUp/PageDown by month. */
export function moveSelection(iso: string, key: string): string | undefined {
  const weekday = (parseIso(iso).getDay() + 6) % 7
  switch (key) {
    case 'ArrowLeft': return dayOffset(iso, -1)
    case 'ArrowRight': return dayOffset(iso, 1)
    case 'ArrowUp': return dayOffset(iso, -7)
    case 'ArrowDown': return dayOffset(iso, 7)
    case 'Home': return dayOffset(iso, -weekday)
    case 'End': return dayOffset(iso, 6 - weekday)
    case 'PageUp': return addMonths(iso, -1)
    case 'PageDown': return addMonths(iso, 1)
  }
}

/** Task text without its trailing `@YYYY-MM-DD` (kept when the date is all there is). */
export function taskLabel(text: string): string {
  return text.replace(/\s+@\d{4}-\d{2}-\d{2}\s*$/, '') || text
}

/** Dated tasks keyed by due date, in input order, with their pending count. */
export function tasksByDay(hits: readonly TaskHit[]): Map<string, DayTasks> {
  const days = new Map<string, DayTasks>()
  for (const hit of hits) {
    if (!hit.due) continue
    let day = days.get(hit.due)
    if (!day) {
      day = { tasks: [], pending: 0 }
      days.set(hit.due, day)
    }
    day.tasks.push(hit)
    if (!hit.done) day.pending += 1
  }
  return days
}
