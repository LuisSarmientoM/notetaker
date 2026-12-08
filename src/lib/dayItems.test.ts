import { describe, expect, it } from 'vitest'
import { breadcrumb, orderDayItems, reminderGroups, wikiSegments } from './dayItems'
import type { Reminder } from './api'

const reminder = (date: string, time: string, text: string, done = false): Reminder => ({ date, time, text, done, copy: 0 })

describe('orderDayItems', () => {
  it('moves done items to the end keeping each group in order', () => {
    const items = [{ id: 'a', done: true }, { id: 'b', done: false }, { id: 'c', done: true }, { id: 'd', done: false }]
    expect(orderDayItems(items).map((item) => item.id)).toEqual(['b', 'd', 'a', 'c'])
    expect(items.map((item) => item.id)).toEqual(['a', 'b', 'c', 'd'])
  })
})

describe('wikiSegments', () => {
  it('splits wikilinks out of plain text, using the alias as label', () => {
    expect(wikiSegments('Actualizar slides del [[Informe de noviembre]] y avisar a [[Gian|Gian P]]')).toEqual([
      { text: 'Actualizar slides del ' },
      { text: 'Informe de noviembre', target: 'Informe de noviembre' },
      { text: ' y avisar a ' },
      { text: 'Gian P', target: 'Gian' },
    ])
  })

  it('keeps text without links or with unclosed brackets as one segment', () => {
    expect(wikiSegments('Cargar horas [[sin cerrar')).toEqual([{ text: 'Cargar horas [[sin cerrar' }])
    expect(wikiSegments('')).toEqual([])
  })
})

describe('breadcrumb', () => {
  it('joins folder segments and the note title', () => {
    expect(breadcrumb('Clientes/Safetica', 'Pendientes diciembre 2026')).toBe('Clientes › Safetica › Pendientes diciembre 2026')
    expect(breadcrumb('', 'JDR')).toBe('JDR')
  })
})

describe('reminderGroups', () => {
  it('groups by day, naming overdue, today and tomorrow', () => {
    const groups = reminderGroups([
      reminder('2026-12-01', '08:00', 'Old'),
      reminder('2026-12-05', '09:00', 'Earlier today'),
      reminder('2026-12-07', '18:00', 'Today'),
      reminder('2026-12-07', '19:00', 'Done today', true),
      reminder('2026-12-08', '07:00', 'Tomorrow'),
      reminder('2026-12-20', '10:00', 'Later'),
    ], '2026-12-07')
    expect(groups.map(({ date, label, overdue, reminders }) => ({ date, label, overdue, texts: reminders.map((entry) => entry.text) }))).toEqual([
      { date: '2026-12-01', label: 'Vencido · martes, 1 de diciembre', overdue: true, texts: ['Old'] },
      { date: '2026-12-05', label: 'Vencido · sábado, 5 de diciembre', overdue: true, texts: ['Earlier today'] },
      { date: '2026-12-07', label: 'Hoy', overdue: false, texts: ['Today', 'Done today'] },
      { date: '2026-12-08', label: 'Mañana', overdue: false, texts: ['Tomorrow'] },
      { date: '2026-12-20', label: 'domingo, 20 de diciembre', overdue: false, texts: ['Later'] },
    ])
  })
})
