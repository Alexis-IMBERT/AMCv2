<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { t } from "./i18n.svelte";

  let {
    title,
    close,
    locked = false,
    full = false,
    children,
  }: {
    title: string;
    close: () => void;
    /** Whether the key Escape would lose something. */
    locked?: boolean;
    /** Whether it takes the whole window. */
    full?: boolean;
    children: Snippet;
  } = $props();

  let dialog: HTMLDialogElement;
  onMount(() => dialog.showModal());
</script>

<dialog
  class={{ full }}
  bind:this={dialog}
  aria-label={title}
  oncancel={(event) => {
    event.preventDefault();
    if (!locked) close();
  }}
  onkeydown={(event) => event.stopPropagation()}
>
  <header>
    <h1>{title}</h1>
    <button type="button" disabled={locked} onclick={close}>{t("close")}</button>
  </header>
  <div class="content">{@render children()}</div>
</dialog>

<style>
  dialog {
    width: min(72rem, 94vw);
    max-width: none;
    height: min(50rem, 92vh);
    max-height: none;
    padding: 0;
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: 10px;
    color: var(--text);
    background: var(--background);
  }
  dialog.full {
    width: 100vw;
    max-width: 100vw;
    height: 100vh;
    border: 0;
    border-radius: 0;
  }
  dialog[open] {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 45%);
  }
  header {
    display: flex;
    gap: 1rem;
    align-items: center;
    justify-content: space-between;
    padding: 0.7rem 1.2rem;
    border-bottom: 1px solid var(--border);
    background: var(--surface);
  }
  .content {
    min-height: 0;
  }
</style>
