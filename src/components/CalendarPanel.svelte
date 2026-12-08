<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { api, type RecurringTasks, type Reminder, type TaskHit } from '../lib/api'
  import { nextReminderTime } from '../lib/reminders'
  import { dayTitle, isoDate, monthGrid, moveSelection, parseIso, taskLabel, tasksByDay } from '../lib/calendar'
  import { breadcrumb, orderDayItems, wikiSegments } from '../lib/dayItems'
  import { colombianHolidays } from '../lib/holidays'
  import { expandRecurring, recurringLabel, type RecurringOccurrence } from '../lib/recurring'

  let { refreshVersion, busy, onOpenDay, onToggle, onSelect, onOpenNote, onClose }: {
    refreshVersion: number
    busy: boolean
    onOpenDay: (iso: string) => void
    onToggle: (task: TaskHit, done: boolean) => Promise<void>
    onSelect: (task: TaskHit) => void
    onOpenNote: (title: string) => void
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
  type DayItem =
    | { kind: 'task'; key: string; done: boolean; task: TaskHit; occurrence?: RecurringOccurrence }
    | { kind: 'reminder'; key: string; done: boolean; reminder: Reminder }
  const reminderDays = $derived.by(() => {
    const perDay = new Map<string, Reminder[]>()
    for (const reminder of settled?.reminders ?? []) {
      const day = perDay.get(reminder.date)
      if (day) day.push(reminder)
      else perDay.set(reminder.date, [reminder])
    }
    return perDay
  })
  const selectedItems = $derived(orderDayItems<DayItem>([
    ...(days.get(selected)?.tasks ?? []).map((task): DayItem => ({ kind: 'task', key: `t:${task.title}:${task.line}`, done: task.done, task })),
    ...(recurringDays.get(selected) ?? []).map((occurrence): DayItem => ({
      kind: 'task', key: `r:${occurrence.task.title}:${occurrence.task.line}`, done: occurrence.done, task: occurrence.task, occurrence,
    })),
    ...(reminderDays.get(selected) ?? []).map((reminder, index): DayItem => ({
      kind: 'reminder', key: `a:${reminder.time}:${reminder.text}:${index}`, done: reminder.done, reminder,
    })),
  ]))
  const loadError = $derived([
    settled?.hits === null ? 'No se pudieron cargar las tareas.' : '',
    settled?.reminders === null ? 'No se pudieron cargar los recordatorios.' : '',
  ].filter(Boolean).join(' '))
  const pendingCount = $derived(selectedItems.filter((item) => !item.done).length)
  const monthName = $derived.by(() => {
    const name = new Intl.DateTimeFormat('es', { month: 'long' }).format(new Date(view.year, view.month, 1, 12))
    return name.charAt(0).toUpperCase() + name.slice(1)
  })
  const initials = ['L', 'M', 'X', 'J', 'V', 'S', 'D']
  const weeks = $derived(Array.from({ length: grid.length / 7 }, (_, index) => grid.slice(index * 7, index * 7 + 7))
    .filter((week) => week.some((cell) => cell.inMonth)))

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

  async function toggleReminder(reminder: Reminder, checkbox: HTMLInputElement) {
    const done = checkbox.checked
    checkbox.checked = reminder.done
    if (toggling || busy) return
    toggling = true
    reminderError = ''
    try {
      await api.setReminderDone(reminder, done)
    } catch (problem) {
      reminderError = errorText(problem)
    } finally {
      toggling = false
      retry += 1
    }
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
        <h2 aria-live="polite"><strong>{monthName}</strong> {view.year}</h2>
        <div class="navs">
          <button type="button" class="nav" aria-label="Mes anterior" onclick={() => shiftMonth(-1)}>‹</button>
          <button type="button" class="nav today-dot" aria-label="Ir a hoy" title="Hoy" onclick={() => select(today, true)}><span></span></button>
          <button type="button" class="nav" aria-label="Mes siguiente" onclick={() => shiftMonth(1)}>›</button>
        </div>
      </header>
      <div class="grid" role="grid" tabindex="-1" bind:this={gridElement} onkeydown={gridKey}>
        <div class="row" role="row">
          {#each initials as initial (initial)}<span class="weekday" role="columnheader">{initial}</span>{/each}
        </div>
        {#each weeks as week (week[0].iso)}
          <div class="row" role="row">
            {#each week as cell, column (cell.iso)}
              {#if cell.inMonth}
                {@const day = days.get(cell.iso)}
                {@const recurring = recurringDays.get(cell.iso)}
                {@const alarms = reminderDays.get(cell.iso)}
                <button type="button" role="gridcell" class="day" class:weekend={column >= 5} class:today={cell.iso === today}
                  class:holiday={holidays.has(cell.iso)} aria-selected={cell.iso === selected} tabindex={cell.iso === selected ? 0 : -1}
                  aria-current={cell.iso === today ? 'date' : undefined} aria-label={dayLabel(cell.iso)}
                  onclick={() => select(cell.iso)} ondblclick={() => { if (!busy) onOpenDay(cell.iso) }}>
                  <span class="number">{cell.day}</span>
                  {#if day || recurring || alarms}
                    <span class="dot" class:all-done={!day?.pending && !recurring?.some((entry) => !entry.done) && !alarms?.some((entry) => !entry.done)}
                      aria-hidden="true"></span>
                  {/if}
                </button>
              {:else}
                <span class="day blank" role="gridcell" aria-hidden="true"></span>
              {/if}
            {/each}
          </div>
        {/each}
      </div>
    </section>

    <section class="pending" aria-label={`Pendientes del ${dayTitle(selected)}`}>
      <div class="pending-head">
        <h3>Pendientes · {pendingCount}</h3>
        <button type="button" class="icon" disabled={busy} aria-label="Abrir nota del día" title="Abrir nota del día"
          onclick={() => onOpenDay(selected)}>
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 1.5h5l3 3v10H4z M9 1.5v3h3 M6 8h4 M6 10.5h4" /></svg>
        </button>
      </div>
      {#if selectedHoliday}<p class="holiday-names">Festivo: {selectedHoliday}</p>{/if}
      {#if loadError}<p class="error" role="alert">{loadError}</p>{/if}
      {#if toggleError || settled?.recurringError || reminderError}
        <p class="error" role="alert">{toggleError || settled?.recurringError || reminderError}</p>
      {/if}
      <div class="list" aria-busy={!settled || toggling}>
        {#if selectedItems.length}
          <ul>
            {#each selectedItems as item (item.key)}
              <li class:done={item.done}>
                {#if item.kind === 'task'}
                  {@const { task, occurrence } = item}
                  {@const label = occurrence ? recurringLabel(task.text) : taskLabel(task.text)}
                  <input type="checkbox" checked={item.done} disabled={busy || toggling}
                    aria-label={occurrence ? `Hecha (recurrente): ${label || task.title}` : `Hecha: ${task.text}`}
                    onchange={(event) => void toggle(task, event.currentTarget, occurrence)} />
                  <div class="body">
                    <p class="text">{#each wikiSegments(label) as segment, index (index)}{#if segment.target}<button type="button"
                      class="wikilink" disabled={busy || toggling} onclick={() => onOpenNote(segment.target!)}>{segment.text}</button>{:else}{segment.text}{/if}{/each}</p>
                    <button type="button" class="source" disabled={busy || toggling} onclick={() => onSelect(task)}>
                      {occurrence ? '↻ ' : ''}{breadcrumb(task.folder, task.title)}
                    </button>
                  </div>
                {:else}
                  {@const { reminder } = item}
                  <input type="checkbox" checked={item.done} disabled={busy || toggling}
                    aria-label={`Hecho: ${reminder.time} ${reminder.text}`}
                    onchange={(event) => void toggleReminder(reminder, event.currentTarget)} />
                  <div class="body">
                    <p class="text">{reminder.text}</p>
                    <span class="source">Recordatorio › {reminder.time}</span>
                  </div>
                  <button type="button" class="remove" disabled={busy || toggling}
                    aria-label={`Eliminar recordatorio: ${reminder.time} ${reminder.text}`}
                    onclick={() => void removeReminder(reminder)}>×</button>
                {/if}
              </li>
            {/each}
          </ul>
        {:else}
          <div class="hint" role="status">
            {#if !settled}
              <p>Cargando…</p>
            {:else if loadError}
              <p>No se puede mostrar la lista completa de este día.</p>
            {:else}
              <p class="hint-title">Nada pendiente este día</p>
              <p>Termina una tarea con <code>@{selected}</code> o crea un recordatorio abajo.</p>
            {/if}
          </div>
        {/if}
      </div>
    </section>

    <form class="add-reminder" onsubmit={addReminder}>
      <label class="time-chip">
        <input type="time" required aria-label="Hora del recordatorio" bind:value={reminderTime} />
      </label>
      <input type="text" required placeholder="Nuevo recordatorio ↵" aria-label={`Nuevo recordatorio para el ${dayTitle(selected)}`}
        bind:value={reminderText} disabled={busy} />
    </form>
  </div>
</dialog>

<style>
  dialog {
    width: min(26rem, calc(100% - 2rem)); max-height: calc(100dvh - 2rem);
    padding: 0; border: 1px solid var(--border); border-radius: 0.9rem;
    background: var(--bg-sidebar); color: var(--text);
  }
  dialog::backdrop { background: var(--bg); opacity: 0.8; }
  .panel { display: flex; flex-direction: column; max-height: calc(100dvh - 2.25rem); overflow: auto; }
  .month { padding: 1.1rem 1.1rem 0.9rem; border-block-end: 1px solid var(--border); }
  header { display: flex; align-items: center; justify-content: space-between; margin-block-end: 0.6rem; }
  h2 { margin: 0; font-size: 1.05rem; font-weight: 400; color: var(--text-muted); }
  h2 strong { color: var(--text); font-weight: 600; }
  .navs { display: flex; align-items: center; gap: 0.15rem; }
  button { padding: 0.35rem 0.55rem; border: 0; border-radius: 0.4rem; background: transparent; color: inherit; }
  button:hover:not(:disabled) { background: var(--bg-active); }
  .nav { width: 1.8rem; height: 1.8rem; padding: 0; color: var(--text-muted); font-size: 1.15rem; line-height: 1; }
  .today-dot span { display: inline-block; width: 0.38rem; height: 0.38rem; border-radius: 50%; background: currentColor; vertical-align: middle; }
  .grid { display: flex; flex-direction: column; gap: 0.2rem; outline: none; }
  .row { display: grid; grid-template-columns: repeat(7, 1fr); gap: 0.2rem; justify-items: center; }
  .weekday { color: var(--text-muted); font-size: 0.72rem; padding-block: 0.25rem; }
  .day { position: relative; display: grid; place-items: center; width: 2.25rem; height: 2.25rem; padding: 0; border-radius: 50%; font-variant-numeric: tabular-nums; font-size: 0.92rem; }
  .day.blank { visibility: hidden; }
  .day.weekend { color: var(--text-muted); }
  .day.holiday { color: var(--error); }
  .day.today { color: var(--accent); font-weight: 700; }
  .day[aria-selected="true"], .day[aria-selected="true"]:hover:not(:disabled) { background: var(--accent); color: var(--bg); font-weight: 700; }
  .day:focus-visible { outline: 2px solid var(--link); outline-offset: 1px; }
  .dot { position: absolute; inset-inline-start: 50%; inset-block-end: 0.22rem; width: 0.28rem; height: 0.28rem; margin-inline-start: -0.14rem; border-radius: 50%; background: var(--accent); }
  .dot.all-done { background: var(--text-muted); }
  .day[aria-selected="true"] .dot { background: var(--bg); }

  .pending { display: flex; flex-direction: column; gap: 0.35rem; padding: 0.85rem 1.1rem 0.6rem; }
  .pending-head { display: flex; align-items: center; justify-content: space-between; }
  h3 { margin: 0; font-size: 0.78rem; font-weight: 600; color: var(--text-muted); }
  .icon { display: grid; place-items: center; width: 1.6rem; height: 1.6rem; padding: 0; color: var(--text-muted); }
  .icon svg { width: 0.95rem; height: 0.95rem; fill: none; stroke: currentColor; stroke-width: 1.2; stroke-linejoin: round; }
  .holiday-names { margin: 0; color: var(--error); font-size: 0.78rem; }
  .list { height: 15rem; overflow-y: auto; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; align-items: flex-start; gap: 0.7rem; padding: 0.6rem 0.1rem; border-block-end: 1px solid var(--border); }
  li input[type="checkbox"] {
    appearance: none; flex: none; width: 1.05rem; height: 1.05rem; margin: 0.15rem 0 0; border: 1.5px solid var(--text-muted);
    border-radius: 50%; background: transparent; cursor: pointer; display: grid; place-items: center;
  }
  li input[type="checkbox"]:checked { border-color: var(--accent); background: var(--accent); }
  li input[type="checkbox"]:checked::after { content: ''; width: 0.3rem; height: 0.55rem; margin-top: -0.12rem; border: solid var(--bg); border-width: 0 2px 2px 0; transform: rotate(45deg); }
  li input[type="checkbox"]:focus-visible { outline: 2px solid var(--link); outline-offset: 2px; }
  .body { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 0.2rem; }
  .text { margin: 0; overflow-wrap: anywhere; line-height: 1.4; }
  li.done .text { color: var(--text-muted); text-decoration: line-through; }
  .wikilink { display: inline; padding: 0; color: var(--link); text-decoration: underline; font: inherit; }
  .wikilink:hover:not(:disabled) { background: transparent; }
  .source { align-self: flex-start; padding: 0; color: var(--text-muted); font-size: 0.78rem; text-align: start; overflow-wrap: anywhere; }
  button.source:hover:not(:disabled) { background: transparent; color: var(--text); }
  .remove { color: var(--text-muted); padding: 0.05rem 0.45rem; opacity: 0; }
  li:hover .remove, .remove:focus-visible { opacity: 1; }
  .hint { height: 100%; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 0.3rem; text-align: center; color: var(--text-muted); font-size: 0.82rem; }
  .hint p { margin: 0; max-width: 18rem; }
  .hint-title { color: var(--text); font-weight: 600; }
  code { font-size: 0.78rem; color: var(--accent); }
  .error { margin: 0; color: var(--error); font-size: 0.82rem; overflow-wrap: anywhere; }

  .add-reminder { display: flex; align-items: center; gap: 0.6rem; margin: 0 1.1rem 1.1rem; padding: 0.4rem; border: 1px solid var(--border); border-radius: 0.6rem; background: var(--bg-input); }
  .time-chip input { padding: 0.3rem 0.5rem; border: 0; border-radius: 0.4rem; background: var(--bg-sidebar); color: var(--text); font-variant-numeric: tabular-nums; color-scheme: dark; }
  .add-reminder input[type="text"] { flex: 1; min-width: 0; padding: 0.3rem 0.2rem; border: 0; background: transparent; color: var(--text); outline: none; }
  .add-reminder input::placeholder { color: var(--text-muted); opacity: 1; }
  .add-reminder:focus-within { border-color: var(--accent); }
</style>
