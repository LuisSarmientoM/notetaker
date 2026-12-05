import { describe, expect, it } from 'vitest'
import type { TaskHit } from './api'
import { expandRecurring, occursOn, recurringLabel } from './recurring'

describe('occursOn', () => {
  it.each([
    ['dia', '2026-12-09', true],
    ['dia', '2026-12-10', true],
    ['semana:3', '2026-12-09', true],
    ['semana:3', '2026-12-10', false],
    ['semana:1,4,7', '2026-12-07', true],
    ['semana:1,4,7', '2026-12-09', false],
    ['semana:1,4,7', '2026-12-10', true],
    ['semana:1,4,7', '2026-12-13', true],
    ['mes:15', '2026-12-15', true],
    ['mes:15', '2026-12-31', false],
    ['mes:31', '2026-02-27', false],
    ['mes:31', '2026-02-28', true],
    ['mes:31', '2028-02-29', true],
    ['mes:31', '2026-04-30', true],
    ['mes:31', '2026-12-31', true],
    ['mes:32', '2026-02-28', false],
    ['dia', '2026-02-30', false],
    ['otro', '2026-12-09', false],
  ])('%s on %s is %s', (rule, iso, expected) => {
    expect(occursOn(rule, iso)).toBe(expected)
  })
})

const hit = (repeat: string | null, title: string, text: string, line = 1, done = false): TaskHit =>
  ({ title, folder: '', line, body_line: line, done, text, due: null, repeat })

it('expands inclusive ranges and matches completion by date, exact text and title, not line', () => {
  const text = 'Aseo @cada miércoles  '
  const weekly = hit('semana:3', 'Casa', text, 7)
  const otherTitle = hit('semana:3', 'Patio', text)
  const otherText = hit('semana:3', 'Casa', text.trimEnd(), 8)
  const daily = hit('dia', 'Lista', 'Comer @cada día')
  const checked = hit('dia', 'Lista', 'Hecha @cada día', 2, true)
  const plain = hit(null, 'Lista', 'Sin fecha', 3)
  expect(expandRecurring([weekly, otherTitle, otherText, daily, checked, plain], [
    { date: '2026-12-02', title: 'Casa', text },
    { date: '2026-12-09', title: 'Casa', text },
  ], '2026-12-08', '2026-12-10')).toEqual([
    { date: '2026-12-08', task: daily, done: false },
    { date: '2026-12-09', task: weekly, done: true },
    { date: '2026-12-09', task: otherTitle, done: false },
    { date: '2026-12-09', task: otherText, done: false },
    { date: '2026-12-09', task: daily, done: false },
    { date: '2026-12-10', task: daily, done: false },
  ])
  expect(expandRecurring([daily], [], '2026-12-10', '2026-12-09')).toEqual([])
  expect(expandRecurring([daily], [], '2026-12-31', '2027-01-01')).toEqual([
    { date: '2026-12-31', task: daily, done: false },
    { date: '2027-01-01', task: daily, done: false },
  ])
})

it('hides the trailing recurrence without dropping other text', () => {
  expect(recurringLabel('Recordar @cada en el texto @CADA miércoles  ')).toBe('Recordar @cada en el texto')
  expect(recurringLabel('@cada día')).toBe('')
})
