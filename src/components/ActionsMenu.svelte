<script lang="ts">
  import { tick } from 'svelte'
  import { api } from '../lib/api'
  import { templatesFolder } from '../lib/sidebar'
  import { formatShortcut, generalShortcuts, type ShortcutModifier } from '../lib/shortcuts'

  let { modifier, collapsed, onSearch, onTasks, onReminders, onNew, onDaily, onTemplate, onBackup }: {
    modifier: ShortcutModifier
    collapsed: boolean
    onSearch: () => void
    onTasks: () => void
    onReminders: () => void
    onNew: (folder?: string) => void
    onDaily: () => void
    onTemplate: (title: string) => void
    onBackup: () => void
  } = $props()

  let open = $state(false)
  let templates = $state<string[]>([])
  let loadError = $state(false)
  let container: HTMLDivElement
  let trigger: HTMLButtonElement
  let menu = $state<HTMLDivElement>()

  const actions: { key?: string; label: string; run: () => void }[] = $derived([
    { key: generalShortcuts.search.key, label: generalShortcuts.search.description, run: onSearch },
    { key: generalShortcuts.tasks.key, label: generalShortcuts.tasks.description, run: onTasks },
    { label: 'Recordatorios', run: onReminders },
    { key: generalShortcuts.newNote.key, label: generalShortcuts.newNote.description, run: () => onNew() },
    { key: generalShortcuts.daily.key, label: 'Nota de hoy', run: onDaily },
    { label: 'Backup ahora', run: onBackup },
  ])

  $effect(() => {
    if (collapsed) open = false
  })

  $effect(() => {
    if (!open) return
    let current = true
    void api.listTemplates().then((list) => { if (current) templates = list })
      .catch(() => { if (current) loadError = true })
    return () => { current = false }
  })

  function entries() {
    return Array.from(menu?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]') ?? [])
  }

  async function show(last = false) {
    templates = []
    loadError = false
    open = true
    await tick()
    if (open) entries().at(last ? -1 : 0)?.focus()
  }

  function close(restoreFocus = false) {
    open = false
    if (restoreFocus) trigger.focus()
  }

  function activate(run: () => void) {
    // Give dialog actions a connected element to restore focus to on close.
    close(true)
    run()
  }

  function outside(event: PointerEvent) {
    if (open && !event.composedPath().includes(container)) close()
  }

  function focusOut(event: FocusEvent) {
    if (open && event.relatedTarget instanceof Node && !container.contains(event.relatedTarget)) close()
  }

  function triggerKeys(event: KeyboardEvent) {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault()
      if (open) entries().at(event.key === 'ArrowUp' ? -1 : 0)?.focus()
      else void show(event.key === 'ArrowUp')
    } else if (open && event.key === 'Escape') {
      event.preventDefault()
      close(true)
    }
  }

  function moveFocus(event: KeyboardEvent) {
    if (event.key === 'Escape' || event.key === 'Tab') {
      // Let native Tab proceed from the trigger, not from the transient menu.
      if (event.key === 'Escape') event.preventDefault()
      close(true)
      return
    }
    if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return
    event.preventDefault()
    const items = entries()
    const index = items.findIndex((item) => item === document.activeElement)
    const next = event.key === 'Home' ? 0 : event.key === 'End' ? items.length - 1
      : event.key === 'ArrowDown' ? (index + 1) % items.length
      : (index - 1 + items.length) % items.length
    items[next]?.focus()
  }
</script>

<svelte:window onpointerdown={outside} />

<div bind:this={container} onfocusout={focusOut}>
  <button id="actions-trigger" type="button" class="trigger" bind:this={trigger}
    aria-label="Acciones" title="Acciones" aria-haspopup="menu" aria-expanded={open}
    aria-controls={open ? 'sidebar-actions' : undefined} onclick={() => open ? close() : show()}
    onkeydown={triggerKeys}>⋮</button>

  {#if open}
    <div class="menu" id="sidebar-actions" role="menu" aria-labelledby="actions-trigger" tabindex="-1"
      bind:this={menu} onkeydown={moveFocus}>
      {#each actions as { key, label, run } (label)}
        <button type="button" role="menuitem" tabindex="-1" onclick={() => activate(run)}>
          <span>{label}</span>{#if key}<kbd>{formatShortcut(key, modifier)}</kbd>{/if}
        </button>
      {/each}
      <div class="separator" role="separator"></div>
      <div role="group" aria-labelledby="actions-template-label">
        <div class="group-label" id="actions-template-label">{templatesFolder}</div>
        {#if loadError}<p role="status">No se pudieron cargar las plantillas.</p>{/if}
        {#each templates as title (title)}
          <button type="button" role="menuitem" tabindex="-1" onclick={() => activate(() => onTemplate(title))}>{title}</button>
        {/each}
        <button type="button" role="menuitem" tabindex="-1" onclick={() => activate(() => onNew(templatesFolder))}>Nueva plantilla</button>
      </div>
    </div>
  {/if}
</div>

<style>
  button { background: transparent; border: 0; border-radius: 0.35rem; }
  .trigger {
    display: grid; place-items: center; width: 1.5rem; height: 1.5rem; padding: 0;
    color: var(--text-muted); font-size: 1.35rem; line-height: 1;
  }
  .trigger:hover, .trigger[aria-expanded="true"] { background: var(--bg-input); color: var(--text); }
  .menu {
    position: absolute; z-index: 1; inset: calc(100% + 0.35rem) 0 auto;
    max-block-size: calc(100dvh - 6rem); overflow: auto; padding: 0.3rem;
    border: 1px solid var(--border); border-radius: 0.5rem; background: var(--bg-sidebar);
    box-shadow: 0 0.5rem 1.25rem rgb(0 0 0 / 40%); font-size: 0.85rem;
  }
  .menu button {
    display: flex; align-items: baseline; justify-content: space-between; gap: 0.3rem;
    inline-size: 100%; text-align: start; overflow-wrap: anywhere; padding: 0.4rem;
  }
  .menu button:is(:hover, :focus) { background: var(--bg-active); }
  .menu button:focus-visible { outline-offset: -2px; }
  kbd { flex: none; color: var(--text-muted); font: inherit; font-size: 0.72rem; }
  .separator { border-block-start: 1px solid var(--border); margin-block: 0.3rem; }
  .group-label, p { padding: 0.35rem 0.4rem; margin: 0; color: var(--text-muted); font-size: 0.75rem; }
</style>
