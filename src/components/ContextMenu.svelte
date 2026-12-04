<script lang="ts">
  import { onMount } from 'svelte'
  import { menuPosition, nextMenuIndex, type MenuEntry, type Point } from '../lib/contextMenu'

  let { anchor, entries, label, restoreFocus, onClose }: {
    anchor: Point
    entries: readonly MenuEntry[]
    label: string
    restoreFocus: () => void
    onClose: () => void
  } = $props()

  let menu: HTMLDivElement
  let position = $state<Point>()

  function fit() {
    position = menuPosition(anchor, menu.getBoundingClientRect(), {
      width: window.innerWidth, height: window.innerHeight,
    })
  }

  onMount(() => {
    fit()
    // Set the fixed position before focusing, so focusing does not scroll the page.
    const first = menu.querySelector<HTMLButtonElement>('button:not(:disabled)') ?? menu
    first.focus({ preventScroll: true })
  })

  function close(restore = false) {
    // Closing clears the parent context that the focus callback reads.
    if (restore) restoreFocus()
    onClose()
  }

  function activate(entry: NonNullable<MenuEntry>) {
    close(true)
    entry.run()
  }

  function outside(event: PointerEvent) {
    if (!event.composedPath().includes(menu)) close()
  }

  function scroll(event: Event) {
    if (!event.composedPath().includes(menu)) close(menu.contains(document.activeElement))
  }

  function keys(event: KeyboardEvent) {
    if (event.key === 'Escape' || event.key === 'Tab') {
      if (event.key === 'Escape') {
        event.preventDefault()
        event.stopPropagation()
      }
      close(true)
      return
    }
    const buttons = Array.from(menu.querySelectorAll('button'))
    const current = buttons.findIndex((button) => button === document.activeElement)
    const next = nextMenuIndex(event.key, current, buttons.map((button) => !button.disabled))
    if (next !== null) {
      event.preventDefault()
      buttons[next].focus()
    }
    // Enter and Space activate the focused native button.
  }
</script>

<svelte:window onpointerdowncapture={outside} onscrollcapture={scroll} onblur={() => close()} onresize={fit} />

<div class="menu" role="menu" aria-label={label} tabindex="-1" bind:this={menu} onkeydown={keys}
  style:left={`${position?.x ?? 8}px`} style:top={`${position?.y ?? 8}px`}>
  {#each entries as entry}
    {#if entry}
      <button type="button" role="menuitem" tabindex="-1" class:danger={entry.danger}
        disabled={entry.disabled} onclick={() => activate(entry)}>{entry.label}</button>
    {:else}
      <div class="separator" role="separator"></div>
    {/if}
  {/each}
</div>

<style>
  .menu {
    position: fixed; z-index: 10; inline-size: max-content; min-inline-size: min(10rem, calc(100vw - 16px));
    max-inline-size: calc(100vw - 16px); max-block-size: calc(100dvh - 16px);
    overflow: auto; overscroll-behavior: contain; padding: 0.3rem;
    border: 1px solid var(--border); border-radius: 0.5rem; background: var(--bg-sidebar);
    box-shadow: 0 0.5rem 1.25rem rgb(0 0 0 / 40%); font-size: 0.85rem;
  }
  button {
    display: block; inline-size: 100%; text-align: start; overflow-wrap: anywhere; padding: 0.4rem;
    background: transparent; border: 0; border-radius: 0.35rem;
  }
  button:enabled:is(:hover, :focus) { background: var(--bg-active); }
  button:focus-visible { outline-offset: -2px; }
  button:disabled { color: var(--text-muted); opacity: 0.65; }
  .danger { color: var(--error); }
  .separator { border-block-start: 1px solid var(--border); margin-block: 0.3rem; }
</style>
