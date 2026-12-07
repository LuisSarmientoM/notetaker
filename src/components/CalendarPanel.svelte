<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { api, type RecurringTasks, type Reminder, type TaskHit } from '../lib/api'
  import { nextReminderTime } from '../lib/reminders'
  import { dayTitle, isoDate, monthGrid, monthTitle, moveSelection, parseIso, taskLabel, tasksByDay, weekdays } from '../lib/calendar'
  import { colombianHolidays } from '../lib/holidays'
  import { expandRecurring, recurringLabel, type RecurringOccurrence } from '../lib/recurring'

  let { refreshVersion, busy, onOpenDay, onToggle, onSelect, onClose }: {
    refreshVersion: number
    busy: boolean
    onOpenDay: (iso: string) => void
    onToggle: (task: TaskHit, done: boolean) => Promise<void>
    onSelect: (task: TaskHit) => void
    onClose: () => void
  } = $props()

  const today = isoDate(new Date())
  let dialog: HTMLDialogElement
  let gridElement: HTMLDivElement
  let selected = $state(today)
  let retry = $state(0)
  let toggling = $state(false)
  let toggleError = $state('')
  let response = $state.raw<{
    from: string; version: number; retry: number; hits: TaskHit[] | null
    recurring: RecurringTasks | null; recurringError: string
    reminders: Reminder[] | null
  }>()
  let reminderTime = $state(nextReminderTime())
  let reminderText = $state('')
  let reminderError = $state('')

  const view = $derived({ year: parseIso(selected).getFullYear(), month: parseIso(selected).getMonth() })
  const grid = $derived(monthGrid(view.year, view.month))
  const range = $derived({ from: grid[0].iso, to: grid[grid.length - 1].iso })
  const firstYear = $derived(parseIso(range.from).getFullYear())
  const lastYear = $derived(parseIso(range.to).getFullYear())
  const holidays = $derived(firstYear === lastYear ? colombianHolidays(firstYear)
    : new Map([...colombianHolidays(firstYear), ...colombianHolidays(lastYear)]))
  const selectedHoliday = $derived(holidays.get(selected)?.join(' y '))
  const settled = $derived(response?.from === range.from && response.version === refreshVersion && response.retry === retry
    ? response : undefined)
  const days = $derived(tasksByDay(settled?.hits ?? []))
  const recurringDays = $derived.by(() => {
    const perDay = new Map<string, RecurringOccurrence[]>()
    if (settled?.recurring) {
      const { tasks, completed } = settled.recurring
      for (const occurrence of expandRecurring(tasks, completed, range.from, range.to)) {
        const day = perDay.get(occurrence.date)
        if (day) day.push(occurrence)
        else perDay.set(occurrence.date, [occurrence])
      }
    }
    return perDay
  })
  const selectedTasks = $derived([
    ...(days.get(selected)?.tasks ?? []).map((task) => ({ task, occurrence: undefined })),
    ...(recurringDays.get(selected) ?? []).map((occurrence) => ({ task: occurrence.task, occurrence })),
  ])
  const reminderDays = $derived.by(() => {
    const perDay = new Map<string, Reminder[]>()
    for (const reminder of settled?.reminders ?? []) {
      const day = perDay.get(reminder.date)
      if (day) day.push(reminder)
      else perDay.set(reminder.date, [reminder])
    }
    return perDay
  })
  const selectedReminders = $derived(reminderDays.get(selected) ?? [])
  const weeks = $derived(Array.from({ length: grid.length / 7 }, (_, index) => grid.slice(index * 7, index * 7 + 7)))

  onMount(() => {
    dialog.showModal()
    void focusSelected()
  })

  $effect(() => {
    const { from, to } = range
    const version = refreshVersion
    const attempt = retry
    let current = true
    void Promise.allSettled([api.listDatedTasks(from, to), api.listRecurringTasks(from, to), api.listReminders(from, to)])
      .then(([dated, recurring, reminders]) => {
        if (!current) return
        response = {
          from, version, retry: attempt,
          hits: dated.status === 'fulfilled' ? dated.value : null,
          recurring: recurring.status === 'fulfilled' ? recurring.value : null,
          recurringError: recurring.status === 'rejected' ? errorText(recurring.reason) : '',
          reminders: reminders.status === 'fulfilled' ? reminders.value : null,
        }
      })
    return () => { current = false }
  })

  async function focusSelected() {
    await tick()
    gridElement?.querySelector<HTMLButtonElement>('[aria-selected="true"]')?.focus()
  }

  function select(iso: string, focus = false) {
    selected = iso
    if (focus) void focusSelected()
  }

  function shiftMonth(months: number) {
    select(moveSelection(selected, months < 0 ? 'PageUp' : 'PageDown') ?? selected)
  }

  function gridKey(event: KeyboardEvent) {
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault()
      if (!busy) onOpenDay(selected)
      return
    }
    const next = moveSelection(selected, event.key)
    if (!next) return
    event.preventDefault()
    select(next, true)
  }

  function dayLabel(iso: string) {
    const count = (days.get(iso)?.tasks.length ?? 0) + (recurringDays.get(iso)?.length ?? 0)
    const tasks = count ? `, ${count} ${count === 1 ? 'tarea' : 'tareas'}` : ''
    const alarms = reminderDays.get(iso)?.length ?? 0
    const reminders = alarms ? `, ${alarms} ${alarms === 1 ? 'recordatorio' : 'recordatorios'}` : ''
    const names = holidays.get(iso)
    return `${dayTitle(iso)}${iso === today ? ', hoy' : ''}${tasks}${reminders}${names ? `, festivo: ${names.join(' y ')}` : ''}`
  }

  function errorText(problem: unknown) {
    return problem instanceof Error ? problem.message : String(problem)
  }

  async function addReminder(event: SubmitEvent) {
    event.preventDefault()
    const text = reminderText.trim()
    if (!text || !reminderTime || busy) return
    reminderError = ''
    try {
      await api.addReminder(selected, reminderTime, text)
      reminderText = ''
    } catch (problem) {
      reminderError = errorText(problem)
    }
    retry += 1
  }

  async function removeReminder(reminder: Reminder) {
    if (busy) return
    reminderError = ''
    try {
      await api.removeReminder(reminder)
    } catch (problem) {
      reminderError = errorText(problem)
    }
    retry += 1
  }

  async function toggle(task: TaskHit, checkbox: HTMLInputElement, occurrence?: RecurringOccurrence) {
    const done = checkbox.checked
    checkbox.checked = occurrence?.done ?? task.done
    if (toggling || busy) return
    toggling = true
    toggleError = ''
    try {
      if (occurrence) {
        await api.setRecurringDone(occurrence.date, task.title, task.text, done)
        retry += 1
      } else {
        await onToggle(task, done)
      }
    } catch (problem) {
      toggleError = errorText(problem)
      retry += 1
    } finally {
      toggling = false
    }
  }
</script>

<dialog bind:this={dialog} aria-modal="true" aria-label="Calendario"
  oncancel={(event) => { event.preventDefault(); onClose() }}
  onclick={(event) => { if (event.target === dialog) onClose() }}>
  <div class="panel">
    <section class="month" aria-label="Mes">
      <header>
        <button type="button" class="nav" aria-label="Mes anterior" onclick={() => shiftMonth(-1)}>‹</button>
        <h2 aria-live="polite">{monthTitle(view.year, view.month)}</h2>
        <button type="button" class="nav" aria-label="Mes siguiente" onclick={() => shiftMonth(1)}>›</button>
      </header>
      <div class="grid" role="grid" tabindex="-1" bind:this={gridElement} onkeydown={gridKey}>
        <div class="row" role="row">
          {#each weekdays as weekday (weekday)}<span class="weekday" role="columnheader">{weekday}</span>{/each}
        </div>
        {#each weeks as week (week[0].iso)}
          <div class="row" role="row">
            {#each week as cell (cell.iso)}
              {@const day = days.get(cell.iso)}
              {@const recurring = recurringDays.get(cell.iso)}
              <button type="button" role="gridcell" class="day" class:outside={!cell.inMonth} class:today={cell.iso === today}
                class:holiday={holidays.has(cell.iso)} aria-selected={cell.iso === selected} tabindex={cell.iso === selected ? 0 : -1}
                aria-current={cell.iso === today ? 'date' : undefined} aria-label={dayLabel(cell.iso)}
                onclick={() => select(cell.iso)} ondblclick={() => { if (!busy) onOpenDay(cell.iso) }}>
                {cell.day}
                {#if reminderDays.has(cell.iso)}<span class="bell" aria-hidden="true"></span>{/if}
                {#if day || recurring}
                  <span class="dot" class:all-done={!day?.pending && !recurring?.some((entry) => !entry.done)} aria-hidden="true"></span>
                {/if}
              </button>
            {/each}
          </div>
        {/each}
      </div>
      <button type="button" class="link today-button" onclick={() => select(today, true)}>Hoy</button>
    </section>

    <section class="day-details" aria-label={dayTitle(selected)}>
      <div class="toolbar">
        <div class="day-heading">
          <h3>{dayTitle(selected)}</h3>
          {#if selectedHoliday}<p class="holiday-names">{selectedHoliday}</p>{/if}
        </div>
        <button type="button" class="close" onclick={onClose}>Cerrar</button>
      </div>
      <button type="button" class="open-day" disabled={busy} onclick={() => onOpenDay(selected)}>Abrir nota del día</button>
      {#if toggleError || settled?.recurringError}<p class="error" role="alert">{toggleError || settled?.recurringError}</p>{/if}
      <ul aria-busy={!settled || toggling}>
        {#each selectedTasks as { task, occurrence } (`${task.title}:${task.line}`)}
          {@const label = occurrence ? recurringLabel(task.text) : taskLabel(task.text)}
          <li>
            <input type="checkbox" checked={occurrence?.done ?? task.done} disabled={busy || toggling}
              aria-label={occurrence ? `Hecha (recurrente): ${label || task.title}` : `Hecha: ${task.text}`}
              onchange={(event) => void toggle(task, event.currentTarget, occurrence)} />
            <button type="button" class="task" disabled={busy || toggling} onclick={() => onSelect(task)}>
              {occurrence ? '↻ ' : ''}{label}<span>{task.title}</span>
            </button>
          </li>
        {/each}
      </ul>
      {#if !settled || settled.hits === null || (settled.recurring && selectedTasks.length === 0)}
        <p class="status" role="status">
          {!settled ? 'Cargando tareas…' : settled.hits === null ? 'No se pudieron cargar las tareas.' : 'Sin tareas para este día'}
        </p>
      {/if}

      <h4>Recordatorios</h4>
      {#if reminderError}<p class="error" role="alert">{reminderError}</p>{/if}
      {#if settled?.reminders === null}
        <p class="status" role="status">No se pudieron cargar los recordatorios.</p>
      {/if}
      {#if selectedReminders.length}
        <ul class="reminders">
          {#each selectedReminders as reminder, index (`${reminder.time}:${reminder.text}:${index}`)}
            <li>
              <span class="time">{reminder.time}</span>
              <span class="reminder-text">{reminder.text}</span>
              <button type="button" class="remove" disabled={busy} aria-label={`Eliminar recordatorio: ${reminder.time} ${reminder.text}`}
                onclick={() => void removeReminder(reminder)}>×</button>
            </li>
          {/each}
        </ul>
      {/if}
      <form class="add-reminder" onsubmit={addReminder}>
        <input type="time" required aria-label="Hora del recordatorio" bind:value={reminderTime} />
        <input type="text" required placeholder="Nuevo recordatorio" aria-label="Texto del recordatorio" bind:value={reminderText} />
        <button type="submit" disabled={busy || !reminderText.trim()}>Añadir</button>
      </form>
    </section>
  </div>
</dialog>

<style>
  dialog {
    width: min(44rem, calc(100% - 2rem)); max-height: calc(100dvh - 2rem);
    padding: 0; border: 1px solid var(--border); border-radius: 0.75rem;
    background: var(--bg-sidebar); color: var(--text);
  }
  dialog::backdrop { background: var(--bg); opacity: 0.8; }
  .panel { display: flex; flex-wrap: wrap; gap: 1rem; padding: 0.85rem; max-height: min(34rem, calc(100dvh - 2.25rem)); overflow: auto; }
  .month { flex: 0 0 auto; display: flex; flex-direction: column; gap: 0.4rem; }
  header { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; }
  h2, h3 { margin: 0; font-size: 0.95rem; font-weight: 600; }
  h2::first-letter, h3::first-letter { text-transform: uppercase; }
  .grid { display: flex; flex-direction: column; gap: 0.15rem; outline: none; }
  .row { display: grid; grid-template-columns: repeat(7, 2.3rem); gap: 0.15rem; }
  .weekday { text-align: center; color: var(--text-muted); font-size: 0.75rem; padding-block: 0.2rem; }
  button { padding: 0.35rem 0.55rem; border: 0; border-radius: 0.4rem; background: transparent; }
  button:hover:not(:disabled) { background: var(--bg-active); }
  .nav { width: 2rem; color: var(--text-muted); font-size: 1.1rem; }
  .day { position: relative; height: 2.3rem; padding: 0; font-variant-numeric: tabular-nums; }
  .day.outside { color: var(--text-muted); opacity: 0.55; }
  .day.today { color: var(--accent); font-weight: 700; }
  .day.holiday { color: var(--error); }
  .day[aria-selected="true"], .day[aria-selected="true"]:hover:not(:disabled) { background: var(--accent); color: var(--bg); font-weight: 700; opacity: 1; }
  .day:focus-visible { outline: 2px solid var(--link); outline-offset: 1px; }
  .dot { position: absolute; inset-inline-start: 50%; inset-block-end: 0.25rem; width: 0.3rem; height: 0.3rem; margin-inline-start: -0.15rem; border-radius: 50%; background: var(--accent); }
  .bell { position: absolute; inset-block-start: 0.25rem; inset-inline-end: 0.3rem; width: 0.3rem; height: 0.3rem; border-radius: 50%; background: var(--link); }
  .day[aria-selected="true"] .bell { background: var(--bg); }
  h4 { margin: 0.4rem 0 0; font-size: 0.85rem; font-weight: 600; color: var(--text-muted); }
  .reminders li { gap: 0.5rem; padding-inline-start: 0.4rem; }
  .time { font-variant-numeric: tabular-nums; color: var(--accent); }
  .reminder-text { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .remove { color: var(--text-muted); padding: 0.1rem 0.45rem; }
  .add-reminder { display: flex; gap: 0.35rem; }
  .add-reminder input { min-width: 0; padding: 0.3rem 0.45rem; border: 1px solid var(--border); border-radius: 0.4rem; background: var(--bg-input); color: var(--text); }
  .add-reminder input[type="text"] { flex: 1; }
  .add-reminder button { border: 1px solid var(--border); background: var(--bg-input); }
  .dot.all-done { background: var(--text-muted); }
  .day[aria-selected="true"] .dot { background: var(--bg); }
  .today-button { align-self: flex-start; color: var(--link); }
  .day-details { flex: 1 1 14rem; min-width: 0; display: flex; flex-direction: column; gap: 0.55rem; }
  .toolbar { display: flex; align-items: center; gap: 0.5rem; }
  .day-heading { flex: 1; }
  .holiday-names { margin: 0.2rem 0 0; color: var(--text-muted); font-size: 0.78rem; }
  .close { color: var(--text-muted); }
  .open-day { align-self: flex-start; border: 1px solid var(--border); background: var(--bg-input); }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; align-items: center; gap: 0.45rem; }
  .task { flex: 1; min-width: 0; color: var(--link); text-align: start; overflow-wrap: anywhere; }
  .task span { display: block; color: var(--text-muted); font-size: 0.78rem; }
  .status { margin: 0.25rem 0.4rem; color: var(--text-muted); font-size: 0.83rem; }
  .error { margin: 0.25rem 0.4rem; color: var(--error); overflow-wrap: anywhere; }
</style>
