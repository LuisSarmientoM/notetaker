import { describe, expect, it } from 'vitest'
import { nextReminderTime } from './reminders'

describe('nextReminderTime', () => {
  it('chooses the next local whole hour even when it is exactly on the hour', () => {
    expect(nextReminderTime(new Date(2026, 11, 5, 8, 0))).toBe('09:00')
    expect(nextReminderTime(new Date(2026, 11, 5, 9, 59, 59))).toBe('10:00')
  })

  it('wraps at local midnight', () => {
    expect(nextReminderTime(new Date(2026, 11, 5, 23, 42))).toBe('00:00')
  })
})
