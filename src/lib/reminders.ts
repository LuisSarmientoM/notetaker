/** The next whole hour on the local clock, wrapping at midnight. */
export function nextReminderTime(now = new Date()): string {
  const hour = (now.getHours() + 1) % 24
  return `${String(hour).padStart(2, '0')}:00`
}
