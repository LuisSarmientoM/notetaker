import { dayOffset, parseIso } from './calendar'

/** Returns Easter Sunday using the anonymous Gregorian algorithm. */
export function easterSunday(year: number): string {
  const a = year % 19
  const b = Math.floor(year / 100)
  const c = year % 100
  const d = Math.floor(b / 4)
  const e = b % 4
  const f = Math.floor((b + 8) / 25)
  const g = Math.floor((b - f + 1) / 3)
  const h = (19 * a + b - d - g + 15) % 30
  const i = Math.floor(c / 4)
  const k = c % 4
  const l = (32 + 2 * e + 2 * i - h - k) % 7
  const m = Math.floor((a + 11 * h + 22 * l) / 451)
  const date = h + l - 7 * m + 114
  const month = Math.floor(date / 31)
  const day = date % 31 + 1
  return `${String(year).padStart(4, '0')}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`
}

const fixed = [
  ['01-01', 'Año Nuevo'],
  ['05-01', 'Día del Trabajo'],
  ['07-20', 'Día de la Independencia'],
  ['08-07', 'Batalla de Boyacá'],
  ['12-08', 'Inmaculada Concepción'],
  ['12-25', 'Navidad'],
] as const

const movedToMonday = [
  ['01-06', 'Día de los Reyes Magos'],
  ['03-19', 'Día de San José'],
  ['06-29', 'San Pedro y San Pablo'],
  ['08-15', 'Asunción de la Virgen'],
  ['10-12', 'Día de la Raza'],
  ['11-01', 'Todos los Santos'],
  ['11-11', 'Independencia de Cartagena'],
] as const

const easterBased = [
  [-3, 'Jueves Santo'],
  [-2, 'Viernes Santo'],
  [43, 'Ascensión del Señor'],
  [64, 'Corpus Christi'],
  [71, 'Sagrado Corazón'],
] as const

/** Lists Colombian public holidays in date order, including Ley Emiliani moves. */
export function colombianHolidays(year: number): Map<string, string[]> {
  const easter = easterSunday(year)
  const dates: [string, string][] = [
    ...fixed.map(([date, name]): [string, string] => [`${year}-${date}`, name]),
    ...easterBased.map(([offset, name]): [string, string] => [dayOffset(easter, offset), name]),
    ...movedToMonday.map(([date, name]): [string, string] => {
      const iso = `${year}-${date}`
      const daysUntilMonday = (8 - parseIso(iso).getDay()) % 7
      return [dayOffset(iso, daysUntilMonday), name]
    }),
  ]

  const holidays = new Map<string, string[]>()
  // Stable sorting keeps Easter-based holidays before Ley Emiliani dates on ties.
  for (const [date, name] of dates.sort(([a], [b]) => a.localeCompare(b))) {
    const names = holidays.get(date)
    if (names) names.push(name)
    else holidays.set(date, [name])
  }
  return holidays
}
