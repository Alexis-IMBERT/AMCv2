<script lang="ts">
  import * as core from "./core";
  import { t } from "./i18n.svelte";

  let {
    project,
    first,
    last,
    answerSheet,
  }: { project: string; first: number; last: number; answerSheet: core.AnswerSheet } = $props();

  let pages = $state.raw<[sheet: number, page: number][]>([]);
  let index = $state(0);
  let image = $state("");
  let error = $state("");
  const current = $derived(pages[index]);
  const page = $derived(current?.[1]);

  $effect(() => {
    let closed = false;
    core.printPages(project, first, last, answerSheet).then(
      (found) => {
        if (closed) return;
        error = "";
        pages = found;
        index = 0;
      },
      (reason: unknown) => {
        if (!closed) error = String(reason);
      },
    );
    return () => (closed = true);
  });
  $effect(() => {
    // The former page must not stay under the new number.
    image = "";
    if (page === undefined) return;
    let closed = false;
    let url = "";
    core.printPage(project, page).then(
      (file) => {
        if (closed) return;
        error = "";
        image = url = URL.createObjectURL(new Blob([file], { type: "image/jpeg" }));
      },
      (reason: unknown) => {
        if (!closed) error = String(reason);
      },
    );
    return () => {
      closed = true;
      URL.revokeObjectURL(url);
    };
  });
</script>

<section aria-label={t("print-preview")}>
  <div class="row">
    <button type="button" disabled={index === 0} aria-label={t("previous")} onclick={() => (index -= 1)}
      >‹</button
    >
    <span>
      {t("print-page", { sheet: current?.[0] ?? 0, index: index + (current ? 1 : 0), count: pages.length })}
    </span>
    <button
      type="button"
      disabled={index >= pages.length - 1}
      aria-label={t("next")}
      onclick={() => (index += 1)}>›</button
    >
  </div>
  {#if error}
    <p class="error" role="alert">{error}</p>
  {:else if image}
    <div class="page"><img src={image} alt={t("print-preview")} /></div>
  {:else}
    <p class="muted">{t("loading")}</p>
  {/if}
</section>

<style>
  section {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    gap: 0.75rem;
    min-width: 0;
    min-height: 0;
    padding: 1rem;
    border-left: 1px solid var(--border);
    background: var(--surface);
  }
  .row {
    display: flex;
    gap: 1rem;
    align-items: center;
    justify-content: center;
  }
  .page {
    min-height: 0;
    text-align: center;
  }
  img {
    max-width: 100%;
    max-height: 100%;
    border: 1px solid var(--border);
    background: #fff;
  }
</style>
