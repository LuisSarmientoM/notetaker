<script lang="ts">
  import { onMount } from 'svelte'

  let { title, folders, onMove, onClose }: {
    title: string
    folders: readonly string[]
    onMove: (folder: string) => void
    onClose: () => void
  } = $props()

  let folder = $state('')
  let dialog: HTMLDialogElement
  let input: HTMLInputElement

  onMount(() => {
    dialog.showModal()
    input.focus()
  })
</script>

<dialog class="note-action-dialog" bind:this={dialog} aria-labelledby="move-title"
  oncancel={(event) => { event.preventDefault(); onClose() }}
  onclick={(event) => { if (event.target === dialog) onClose() }}>
  <form onsubmit={(event) => { event.preventDefault(); onMove(folder.trim()) }}>
    <h2 id="move-title">Mover «{title}»</h2>
    <label for="move-folder">Carpeta de destino</label>
    <input id="move-folder" bind:this={input} bind:value={folder} list="move-folders" placeholder="Raíz"
      aria-describedby="move-description" />
    <datalist id="move-folders">
      {#each folders as path (path)}<option value={path}></option>{/each}
    </datalist>
    <p id="move-description">Deja el campo vacío para mover la nota a la raíz.</p>
    <footer>
      <button type="button" onclick={onClose}>Cancelar</button>
      <button class="primary" type="submit">Mover</button>
    </footer>
  </form>
</dialog>
