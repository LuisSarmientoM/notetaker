import { describe, expect, it } from 'vitest'
import { colombianHolidays, easterSunday } from './holidays'

describe('easter', () => {
  it.each([[2024, '2024-03-31'], [2025, '2025-04-20'], [2026, '2026-04-05'], [2027, '2027-03-28']])('%i → %s', (year, iso) => {
    expect(easterSunday(year)).toBe(iso)
  })
})

describe('Colombian public holidays', () => {
  it('lists the 2026 calendar with Ley Emiliani moves to Monday', () => {
    expect(Object.fromEntries(colombianHolidays(2026))).toEqual({
      '2026-01-01': ['Año Nuevo'],
      '2026-01-12': ['Día de los Reyes Magos'],
      '2026-03-23': ['Día de San José'],
      '2026-04-02': ['Jueves Santo'],
      '2026-04-03': ['Viernes Santo'],
      '2026-05-01': ['Día del Trabajo'],
      '2026-05-18': ['Ascensión del Señor'],
      '2026-06-08': ['Corpus Christi'],
      '2026-06-15': ['Sagrado Corazón'],
      '2026-06-29': ['San Pedro y San Pablo'],
      '2026-07-20': ['Día de la Independencia'],
      '2026-08-07': ['Batalla de Boyacá'],
      '2026-08-17': ['Asunción de la Virgen'],
      '2026-10-12': ['Día de la Raza'],
      '2026-11-02': ['Todos los Santos'],
      '2026-11-16': ['Independencia de Cartagena'],
      '2026-12-08': ['Inmaculada Concepción'],
      '2026-12-25': ['Navidad'],
    })
  })

  it('keeps fixed holidays on weekends and stacks two holidays on the same Monday', () => {
    const holidays = colombianHolidays(2025)
    expect(holidays.get('2025-07-20')).toEqual(['Día de la Independencia'])
    expect(holidays.get('2025-06-30')).toEqual(['Sagrado Corazón', 'San Pedro y San Pablo'])
    expect(holidays.get('2025-01-06')).toEqual(['Día de los Reyes Magos'])
    expect(holidays.get('2025-08-18')).toEqual(['Asunción de la Virgen'])
  })
})
