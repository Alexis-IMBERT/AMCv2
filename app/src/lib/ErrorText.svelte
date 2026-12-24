<script lang="ts">
  import { t } from "./i18n.svelte";

  /** LaTeX can give many lines: only the first ones are shown at once. */
  let { text }: { text: string } = $props();
  const SHOWN = 3;
  const lines = $derived(text.trim().split("\n"));
</script>

<div class="error" role="alert">
  <p>{lines.slice(0, SHOWN).join("\n")}</p>
  {#if lines.length > SHOWN}
    <details>
      <summary>{t("whole-error")}</summary>
      <pre>{lines.slice(SHOWN).join("\n")}</pre>
    </details>
  {/if}
</div>

<style>
  div {
    min-width: 0;
  }
  p,
  pre {
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
  pre {
    max-height: 16rem;
    margin: 0.5rem 0 0;
    overflow: auto;
    font-size: 0.85rem;
  }
  summary {
    cursor: pointer;
  }
</style>
