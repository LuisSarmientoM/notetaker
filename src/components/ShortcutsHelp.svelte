<script lang="ts">
  import { onMount } from 'svelte'
  import { formatShortcut, generalShortcuts, shortcutGroups, type ShortcutModifier } from '../lib/shortcuts'

  let { modifier, onClose }: { modifier: ShortcutModifier; onClose: () => void } = $props()
  let dialog: HTMLDialogElement
  let closeButton: HTMLButtonElement

  onMount(() => {
    dialog.showModal()
    closeButton.focus()
  })
</script>

<dialog bind:this={dialog} aria-modal="true" aria-labelledby="shortcuts-title"
  oncancel={(event) => { event.preventDefault(); onClose() }}
  onclick={(event) => { if (event.target === dialog) onClose() }}>
  <div class="panel">
    <header>
      <h2 id="shortcuts-title">{generalShortcuts.help.description}</h2>
      <button type="button" bind:this={closeButton} onclick={onClose}>Cerrar</button>
    </header>
    {#each shortcutGroups as group (group.title)}
      <section>
        <h3>{group.title}</h3>
        <dl>
          {#each group.shortcuts as { key, description } (key)}
            <div>
              <dt><kbd>{group.modified ? formatShortcut(key, modifier) : key}</kbd></dt>
              <dd>{description}</dd>
            </div>
          {/each}
        </dl>
      </section>
    {/each}
  </div>
</dialog>

<style>
  dialog {
    width: min(38rem, calc(100% - 2rem)); max-height: calc(100dvh - 2rem);
    padding: 0; border: 1px solid var(--border); border-radius: 0.75rem;
    background: var(--bg-sidebar); color: var(--text);
  }
  dialog::backdrop { background: var(--bg); opacity: 0.8; }
  .panel { padding: 0.85rem; }
  header { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; }
  h2 { font-size: 1.1rem; margin: 0; }
  h3 { color: var(--text-muted); font-size: 0.85rem; margin: 0.85rem 0 0.35rem; }
  dl, dd { margin: 0; }
  dl > div { display: grid; grid-template-columns: minmax(5.75rem, 1fr) 3fr; gap: 0.5rem; padding: 0.25rem 0; }
  kbd, button { border: 0; border-radius: 0.4rem; padding: 0.25rem 0.45rem; background: var(--bg-input); color: var(--text); }
  button:hover { background: var(--bg-active); }
</style>
