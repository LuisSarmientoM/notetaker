import { describe, expect, it } from 'vitest'
import { dayOffset, isoDate, monthGrid, monthTitle, moveSelection, taskLabel, tasksByDay } from './calendar'
import type { TaskHit } from './api'

describe('calendar grid', () => {
  it('formats local dates as zero-padded ISO', () => {
    expect(isoDate(new Date(2026, 0, 5))).toBe('2026-01-05')
  })

  it('builds six Monday-first weeks around the month', () => {
    const grid = monthGrid(2026, 11)
    expect(grid).toHaveLength(42)
    expect(grid[0]).toEqual({ iso: '2026-11-30', day: 30, inMonth: false })
    expect(grid[1]).toEqual({ iso: '2026-12-01', day: 1, inMonth: true })
    expect(grid.filter((cell) => cell.inMonth)).toHaveLength(31)
    expect(grid[41].iso).toBe('2027-01-10')
  })

  it('starts on the 1st when the month begins on a Monday', () => {
    expect(monthGrid(2026, 5)[0]).toEqual({ iso: '2026-06-01', day: 1, inMonth: true })
  })

  it('names the month in Spanish', () => {
    expect(monthTitle(2026, 11)).toBe('diciembre de 2026')
  })

  it('adds days across month and year boundaries', () => {
    expect(dayOffset('2026-12-31', 1)).toBe('2027-01-01')
    expect(dayOffset('2026-03-01', -1)).toBe('2026-02-28')
  })
})

describe('keyboard navigation', () => {
  it.each([
    ['ArrowRight', '2026-12-06'],
    ['ArrowLeft', '2026-12-04'],
    ['ArrowDown', '2026-12-12'],
    ['ArrowUp', '2026-11-28'],
    ['Home', '2026-11-30'],
    ['End', '2026-12-06'],
    ['PageDown', '2027-01-05'],
    ['PageUp', '2026-11-05'],
  ])('%s from Saturday 2026-12-05 goes to %s', (key, expected) => {
    expect(moveSelection('2026-12-05', key)).toBe(expected)
  })

  it('clamps month jumps to the last day of the target month', () => {
    expect(moveSelection('2026-01-31', 'PageDown')).toBe('2026-02-28')
  })

  it('ignores other keys', () => {
    expect(moveSelection('2026-12-05', 'a')).toBeUndefined()
  })
})

describe('task label', () => {
  it('hides the trailing due date the selected day already shows', () => {
    expect(taskLabel('Llamar a Ana @2026-12-05  ')).toBe('Llamar a Ana')
    expect(taskLabel('@2026-12-05')).toBe('@2026-12-05')
    expect(taskLabel('correo a@2026-12-05')).toBe('correo a@2026-12-05')
  })
})

describe('tasks by day', () => {
  const hit = (due: string | null, done: boolean): TaskHit =>
    ({ title: 'N', folder: '', line: 1, body_line: 1, done, text: 't', due, repeat: null })

  it('groups dated tasks and counts pending ones', () => {
    const days = tasksByDay([hit('2026-12-05', false), hit('2026-12-05', true), hit('2026-12-06', true), hit(null, false)])
    expect([...days.keys()]).toEqual(['2026-12-05', '2026-12-06'])
    expect(days.get('2026-12-05')).toMatchObject({ pending: 1 })
    expect(days.get('2026-12-05')?.tasks).toHaveLength(2)
    expect(days.get('2026-12-06')).toMatchObject({ pending: 0 })
  })
})
