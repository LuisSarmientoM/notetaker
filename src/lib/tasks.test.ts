import { describe, expect, it } from 'vitest'
import type { TaskHit } from './api'
import { groupTasks, taskQuery } from './tasks'

describe('taskQuery', () => {
  it.each([
    ['', false, ''],
    ['   ', true, 'hechas'],
    ['  t:proyecto f:Diario s:agent  ', false, 't:proyecto f:Diario s:agent'],
    ['  t:proyecto f:Diario s:agent  ', true, 't:proyecto f:Diario s:agent hechas'],
    ['f:"Mi diario" entregar hoy', true, 'f:"Mi diario" entregar hoy hechas'],
  ])('builds the backend query for %j with Hechas=%s', (filter, done, query) => {
    expect(taskQuery(filter, done)).toBe(query)
  })
})

describe('groupTasks', () => {
  it('returns no groups for no results', () => {
    expect(groupTasks([])).toEqual([])
  })

  it('preserves first note appearance and task order, grouping by note rather than folder', () => {
    const task = (title: string, line: number, done = false): TaskHit =>
      ({ title, folder: 'Diario', line, body_line: line - 3, done, text: `Tarea ${line}`, due: null, repeat: null })
    const first = task('Zeta', 9)
    const other = task('Alfa', 4)
    const last = task('Zeta', 6, true)
    expect(groupTasks([first, other, last])).toEqual([
      { title: 'Zeta', folder: 'Diario', tasks: [first, last] },
      { title: 'Alfa', folder: 'Diario', tasks: [other] },
    ])
  })
})
