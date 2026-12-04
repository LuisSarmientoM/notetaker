<script lang="ts">
  import { onMount } from 'svelte'

  let { title, onConfirm, onClose }: { title: string; onConfirm: () => void; onClose: () => void } = $props()
  let dialog: HTMLDialogElement
  let cancelButton: HTMLButtonElement

  onMount(() => {
    dialog.showModal()
    cancelButton.focus()
  })
</script>

<dialog class="note-action-dialog" bind:this={dialog} aria-labelledby="delete-title" aria-describedby="delete-description"
  oncancel={(event) => { event.preventDefault(); onClose() }}
  onclick={(event) => { if (event.target === dialog) onClose() }}>
  <div>
    <h2 id="delete-title">¿Eliminar «{title}»?</h2>
    <p id="delete-description">Se moverá a la papelera (.papelera/). La papelera se vacía automáticamente el primer día de cada mes.</p>
    <footer>
      <button bind:this={cancelButton} type="button" onclick={onClose}>Cancelar</button>
      <button class="danger" type="button" onclick={onConfirm}>Eliminar</button>
    </footer>
  </div>
</dialog>
