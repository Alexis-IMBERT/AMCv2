<script lang="ts">
  import type { Note, Subject } from "./core";
  import { t } from "./i18n.svelte";
  import { isBusy, type Preparation } from "./work.svelte";

  let {
    project,
    work,
    subject,
    isKept,
    open,
    edit,
  }: {
    project: string;
    work: Preparation;
    subject: Subject;
    isKept: boolean;
    open: () => void;
    /** Opens the visual editor. */
    edit: () => void;
  } = $props();

  let question = $state<HTMLElement>();
  $effect(() => question?.focus());

  /** The most important first. */
  const reasons = ["lost", "file", "figure", "copied", "random", "changed", "option", "preamble"] as const;
  const groups = $derived(
    reasons
      .map((reason) => ({ reason, notes: notes(reason) }))
      .filter(({ notes }) => notes.length > 0),
  );
  function notes(reason: Note["reason"]) {
    return (work.converted?.notes ?? []).filter((note) => note.reason === reason);
  }
</script>

<div class="row" data-guide="subject-source">
  <span class="path">{subject.source}</span>
  {#if subject.typst && !isKept}
    <button class="primary" disabled={isBusy(project)} onclick={edit}>{t("edit-open")}</button>
  {/if}
  <button onclick={open}>{t("open-source")}</button>
</div>
{#if !isKept}
  {#if work.convertQuestion}
    <div
      class="notice"
      role="alertdialog"
      tabindex="-1"
      aria-label={t("convert")}
      bind:this={question}
      onkeydown={(event) => {
        if (event.key === "Escape") work.convertQuestion = false;
      }}
    >
      <p>{t("commands-question")}</p>
      <button onclick={() => work.convert(true)}>{t("commands-yes")}</button>
      <button onclick={() => (work.convertQuestion = false)}>{t("cancel")}</button>
    </div>
  {:else if !subject.typst}
    <div class="row">
      <span class="muted">{t("convert-hint")}</span>
      <button disabled={isBusy(project)} onclick={() => work.convert()}>
        {work.converting ? t("converting") : t("convert")}
      </button>
    </div>
  {/if}
  {#if work.converted}
    <div class="result" role="status">
      <p>{t("converted", { name: work.converted.name })}</p>
      {#each groups as { reason, notes } (reason)}
        <details open={reason === "lost" || reason === "file"}>
          <summary>{t(`note-${reason}`, { count: notes.length })}</summary>
          <p class="muted">{t(`note-${reason}-hint`)}</p>
          <ul>
            {#each notes as note, index (index)}
              <li>{t("note-line", { line: note.line })} <code>{note.latex}</code></li>
            {/each}
          </ul>
        </details>
      {/each}
    </div>
  {/if}
  {#if subject.others.length > 0}
    <h3>{t("other-sources")}</h3>
    <p class="muted">{t("other-sources-hint")}</p>
    {#each subject.others as name (name)}
      <div class="row">
        <span class="path">{name}</span>
        <button
          aria-label={`${t("use-source")} : ${name}`}
          disabled={isBusy(project)}
          onclick={() => work.useSource(name)}>{t("use-source")}</button
        >
      </div>
    {/each}
  {/if}
{/if}

<style>
  .row {
    display: flex;
    gap: 1rem;
    align-items: center;
    justify-content: space-between;
    width: 100%;
  }
  .row .path {
    flex: 1;
  }
  .row button {
    flex: none;
  }
  .path,
  code {
    overflow-wrap: anywhere;
  }
  h3 {
    margin: 0;
    font-size: 1rem;
  }
  .result {
    width: 100%;
    min-width: 0;
  }
  .result p {
    margin: 0 0 0.4rem;
  }
  .result details p {
    margin: 0.2rem 0 0;
  }
  summary {
    cursor: pointer;
  }
  ul {
    max-height: 14rem;
    margin: 0.3rem 0 0.6rem;
    padding-left: 1.4rem;
    overflow: auto;
  }
</style>
