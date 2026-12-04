<script lang="ts">
  import { onMount } from 'svelte'
  import { api, type TaskHit } from '../lib/api'
  import { groupTasks, taskQuery } from '../lib/tasks'

  let { refreshVersion, busy, onToggle, onSelect, onClose }: {
    refreshVersion: number
    busy: boolean
    onToggle: (task: TaskHit, done: boolean) => Promise<void>
    onSelect: (task: TaskHit) => void
    onClose: () => void
  } = $props()

  let dialog: HTMLDialogElement
  let input: HTMLInputElement
  let filter = $state('')
  let includeDone = $state(false)
  let retry = $state(0)
  let toggling = $state(false)
  let toggleError = $state('')
  let response = $state.raw<{ query: string; version: number; retry: number; hits: TaskHit[] | null }>()
  const query = $derived(taskQuery(filter, includeDone))
  const settled = $derived(response?.query === query && response.version === refreshVersion && response.retry === retry
    ? response : undefined)
  const groups = $derived(groupTasks(settled?.hits ?? []))

  onMount(() => {
    dialog.showModal()
    input.focus()
  })

  $effect(() => {
    const requestQuery = query
    const version = refreshVersion
    const attempt = retry
    let current = true
    function finish(hits: TaskHit[] | null) {
      if (current && query === requestQuery && refreshVersion === version && retry === attempt) {
        response = { query: requestQuery, version, retry: attempt, hits }
      }
    }
    const timer = setTimeout(() => {
      void api.listTasks(requestQuery).then(finish, () => finish(null))
    }, 120)
    return () => {
      current = false
      clearTimeout(timer)
    }
  })

  async function toggle(task: TaskHit, checkbox: HTMLInputElement) {
    const done = checkbox.checked
    // Keep the checkbox in sync with the indexed result until the write is confirmed.
    checkbox.checked = task.done
    if (toggling || busy) return
    toggling = true
    toggleError = ''
    try {
      await onToggle(task, done)
    } catch (problem) {
      toggleError = problem instanceof Error ? problem.message : String(problem)
      retry += 1
    } finally {
      toggling = false
    }
  }
</script>

<dialog bind:this={dialog} aria-modal="true" aria-label="Tareas"
  oncancel={(event) => { event.preventDefault(); onClose() }}
  onclick={(event) => { if (event.target === dialog) onClose() }}>
  <div class="panel">
    <div class="toolbar">
      <input bind:this={input} bind:value={filter} type="search" aria-label="Filtrar tareas"
        placeholder="Filtrar tareas… t:proyecto f:Diario s:agent" />
      <button type="button" class="close" onclick={onClose}>Cerrar</button>
    </div>
    <label class="filter"><input type="checkbox" bind:checked={includeDone} /> Hechas</label>
    {#if toggleError}<p class="error" role="alert">{toggleError}</p>{/if}
    <div class="results" aria-busy={!settled || toggling}>
      {#each groups as group (group.title)}
        <section>
          <h2>{group.title}{#if group.folder} <span>{group.folder}</span>{/if}</h2>
          <ul>
            {#each group.tasks as task (task.line)}
              <li>
                <input type="checkbox" checked={task.done} disabled={busy || toggling}
                  aria-label={task.text ? `Hecha: ${task.text}` : `Hecha: línea ${task.body_line}`}
                  onchange={(event) => void toggle(task, event.currentTarget)} />
                <button type="button" class="task" disabled={busy || toggling} onclick={() => onSelect(task)}>
                  {task.text || `Línea ${task.body_line}`}
                </button>
              </li>
            {/each}
          </ul>
        </section>
      {/each}
    </div>
    {#if groups.length === 0}
      <p class="status" role="status">
        {!settled ? 'Cargando tareas…' : settled.hits === null ? 'No se pudieron cargar las tareas.' : includeDone ? 'Sin tareas' : 'Sin tareas pendientes'}
      </p>
    {/if}
  </div>
</dialog>

<style>
  dialog {
    width: min(38rem, calc(100% - 2rem)); max-height: calc(100dvh - 2rem);
    padding: 0; border: 1px solid var(--border); border-radius: 0.75rem;
    background: var(--bg-sidebar); color: var(--text);
  }
  dialog::backdrop { background: var(--bg); opacity: 0.8; }
  .panel {
    display: flex; flex-direction: column; gap: 0.65rem;
    max-height: min(34rem, calc(100dvh - 2.25rem)); padding: 0.85rem;
  }
  .toolbar { display: flex; gap: 0.5rem; }
  input[type="search"] {
    flex: 1; width: 100%; min-width: 0; padding: 0.55rem 0.65rem;
    border: 1px solid var(--border); border-radius: 0.4rem; background: var(--bg-input);
  }
  input::placeholder { color: var(--text-muted); opacity: 1; }
  .filter, li { display: flex; align-items: center; gap: 0.45rem; }
  .filter, .status, h2 span { color: var(--text-muted); font-size: 0.83rem; }
  .status, .error { margin: 0.25rem 0.4rem; }
  .error { color: var(--error); overflow-wrap: anywhere; }
  .results { min-height: 0; overflow: auto; }
  section + section { margin-top: 0.65rem; }
  h2 { margin: 0 0 0.2rem; font-size: 0.95rem; overflow-wrap: anywhere; }
  h2 span { margin-inline-start: 0.35rem; font-weight: normal; }
  ul { list-style: none; margin: 0; padding: 0; }
  button { padding: 0.35rem 0.55rem; border: 0; border-radius: 0.4rem; background: transparent; }
  button:hover:not(:disabled) { background: var(--bg-active); }
  .close { color: var(--text-muted); }
  .task { flex: 1; min-width: 0; color: var(--link); text-align: start; overflow-wrap: anywhere; }
</style>
