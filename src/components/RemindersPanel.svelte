<script lang="ts">
  import { onMount } from 'svelte'
  import { api, type Reminder } from '../lib/api'
  import { isoDate } from '../lib/calendar'
  import { reminderGroups } from '../lib/dayItems'

  let { busy, onClose }: { busy: boolean; onClose: () => void } = $props()

  const today = isoDate(new Date())
  let dialog: HTMLDialogElement
  let retry = $state(0)
  let working = $state(false)
  let error = $state('')
  let response = $state.raw<{ retry: number; reminders: Reminder[] | null }>()
  const settled = $derived(response?.retry === retry ? response : undefined)
  const groups = $derived(reminderGroups(settled?.reminders ?? [], today))

  onMount(() => dialog.showModal())

  $effect(() => {
    const attempt = retry
    let current = true
    void api.listOpenReminders().then((reminders) => reminders, () => null).then((reminders) => {
      if (current) response = { retry: attempt, reminders }
    })
    return () => { current = false }
  })

  async function run(action: () => Promise<void>) {
    if (working || busy) return
    working = true
    error = ''
    try {
      await action()
    } catch (problem) {
      error = problem instanceof Error ? problem.message : String(problem)
    } finally {
      working = false
      retry += 1
    }
  }

  function toggle(reminder: Reminder, checkbox: HTMLInputElement) {
    const done = checkbox.checked
    checkbox.checked = reminder.done
    void run(() => api.setReminderDone(reminder, done))
  }
</script>

<dialog bind:this={dialog} aria-modal="true" aria-label="Recordatorios"
  oncancel={(event) => { event.preventDefault(); onClose() }}
  onclick={(event) => { if (event.target === dialog) onClose() }}>
  <div class="panel">
    <div class="toolbar">
      <h2>Recordatorios</h2>
      <button type="button" class="close" onclick={onClose}>Cerrar</button>
    </div>
    <p class="hint">Próximos y sin terminar. Se crean desde el calendario.</p>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="results" aria-busy={!settled || working}>
      {#each groups as group (group.date)}
        <section>
          <h3 class:overdue={group.overdue}>{group.label}</h3>
          <ul>
            {#each group.reminders as reminder, index (`${reminder.time}:${reminder.text}:${index}`)}
              <li class:done={reminder.done}>
                <input type="checkbox" checked={reminder.done} disabled={busy || working}
                  aria-label={`Hecho: ${reminder.time} ${reminder.text}`}
                  onchange={(event) => toggle(reminder, event.currentTarget)} />
                <span class="time">{reminder.time}</span>
                <span class="text">{reminder.text}</span>
                <button type="button" class="remove" disabled={busy || working}
                  aria-label={`Eliminar recordatorio: ${reminder.time} ${reminder.text}`}
                  onclick={() => void run(() => api.removeReminder(reminder))}>×</button>
              </li>
            {/each}
          </ul>
        </section>
      {/each}
    </div>
    {#if groups.length === 0}
      <p class="status" role="status">
        {!settled ? 'Cargando recordatorios…' : settled.reminders === null ? 'No se pudieron cargar los recordatorios.' : 'No hay recordatorios próximos ni pendientes.'}
      </p>
    {/if}
  </div>
</dialog>

<style>
  dialog {
    width: min(30rem, calc(100% - 2rem)); max-height: calc(100dvh - 2rem);
    padding: 0; border: 1px solid var(--border); border-radius: 0.75rem;
    background: var(--bg-sidebar); color: var(--text);
  }
  dialog::backdrop { background: var(--bg); opacity: 0.8; }
  .panel { display: flex; flex-direction: column; gap: 0.55rem; max-height: min(34rem, calc(100dvh - 2.25rem)); padding: 0.85rem; }
  .toolbar { display: flex; align-items: center; justify-content: space-between; }
  h2 { margin: 0; font-size: 0.95rem; }
  h3 { margin: 0 0 0.25rem; font-size: 0.78rem; font-weight: 600; color: var(--text-muted); }
  h3::first-letter { text-transform: uppercase; }
  h3.overdue { color: var(--error); }
  .hint, .status { margin: 0; color: var(--text-muted); font-size: 0.8rem; }
  .error { margin: 0; color: var(--error); overflow-wrap: anywhere; }
  .results { min-height: 0; overflow: auto; }
  section + section { margin-top: 0.7rem; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; align-items: center; gap: 0.5rem; padding: 0.3rem 0.2rem; border-block-end: 1px solid var(--border); }
  li.done .text { color: var(--text-muted); text-decoration: line-through; }
  .time { font-variant-numeric: tabular-nums; color: var(--accent); font-size: 0.85rem; }
  .text { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  button { padding: 0.35rem 0.55rem; border: 0; border-radius: 0.4rem; background: transparent; }
  button:hover:not(:disabled) { background: var(--bg-active); }
  .close, .remove { color: var(--text-muted); }
  .remove { padding: 0.1rem 0.45rem; }
</style>
