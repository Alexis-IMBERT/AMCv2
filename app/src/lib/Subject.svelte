<script lang="ts">
  import { onMount, untrack } from "svelte";
  import * as core from "./core";
  import EditorView from "./EditorView.svelte";
  import ErrorText from "./ErrorText.svelte";
  import Source from "./Source.svelte";
  import { t } from "./i18n.svelte";
  import PrintView from "./Print.svelte";
  import { isBusy, preparation, projectSettings } from "./work.svelte";

  let {
    project,
    made,
    isKept,
    openProject,
  }: {
    project: string;
    /** Number of sheets of the current documents. */
    made: number;
    isKept: boolean;
    openProject: (path: string) => void;
  } = $props();

  const work = untrack(() => preparation(project));
  const settings = untrack(() => projectSettings(project));
  const letters = $derived(work.subject?.missing_letters ?? []);
  let openError = $state("");
  let isPrinting = $state(false);
  let isEditing = $state(false);
  const isMade = $derived(
    work.subject?.documents.some(({ kind, exists }) => kind === "subject" && exists) ?? false,
  );

  async function open(document: number | null) {
    openError = "";
    try {
      await core.openDocument(project, document);
    } catch (reason) {
      openError = String(reason);
    }
  }
  const sheets = $derived(settings.values["nombre_copies"] ?? "0");
  const isOtherNumber = $derived(isMade && Number(sheets) > 0 && Number(sheets) !== made);
  const mustMake = $derived(!isMade || work.subject?.outdated || isOtherNumber);
  let saving: Promise<void> = Promise.resolve();
  function changeSheets(value: string) {
    settings.set("nombre_copies", value.trim() || "0");
    saving = settings.save();
  }
  async function make() {
    // The click that leaves the field also saves it.
    await saving;
    if (settings.wrong || settings.error) return;
    await work.start();
  }
  $effect(() => {
    // The source may choose some options.
    if (work.finished > 0) untrack(() => void settings.load());
  });
  let question = $state<HTMLElement>();
  $effect(() => {
    question?.focus();
    question?.scrollIntoView({ block: "nearest" });
  });
  onMount(() => {
    void work.load();
    void settings.load();
  });
</script>

<section>
  {#if work.subject}
    <h2>{t("source")}</h2>
    <Source {project} {work} subject={work.subject} {isKept} open={() => open(null)} edit={() => (isEditing = true)} />
    {#if isKept}
      <p class="muted">{t("sheets-count", { count: made })}</p>
    {:else}
      <label data-guide="subject-sheets">
        {t("set-nombre_copies")}
        <input
          type="number"
          min="0"
          step="1"
          disabled={work.busy || !settings.stored}
          value={Number(sheets) > 0 ? sheets : ""}
          aria-invalid={settings.wrong === "nombre_copies"}
          aria-describedby="sheets-hint"
          onchange={(event) => changeSheets(event.currentTarget.value)}
        />
      </label>
      <!-- Always there: the buttons below must not move before a click ends. -->
      <p id="sheets-hint" class={isOtherNumber ? "warning" : "muted"} role="status">
        {#if settings.wrong}
          <span class="error">{t("settings-wrong", { name: t(`set-${settings.wrong}`) })}</span>
        {:else if settings.error}
          <span class="error">{settings.error}</span>
        {:else if isOtherNumber}
          {t("sheets-changed", { count: made })}
        {:else}
          {t("sheets-hint")}
        {/if}
      </p>
    {/if}
    <h2>{t("documents")}</h2>
    <ul>
      {#each work.subject.documents as document, index (document.kind)}
        <li class="row">
          <span>{t(`document-${document.kind}`)}</span>
          {#if document.exists}
            <button
              aria-label={`${t("open")} : ${t(`document-${document.kind}`)}`}
              onclick={() => open(index)}>{t("open")}</button
            >
          {:else}
            <span class="muted">{t("document-missing")}</span>
          {/if}
        </li>
      {/each}
    </ul>
    {#if isKept}<p class="muted">{t("kept-subject-hint")}</p>{/if}
    {#if isMade && work.subject.outdated && !isKept}
      <p class="notice">{t("subject-outdated")}</p>
    {/if}
    {#if work.question}
      <div
        class="notice"
        role="alertdialog"
        tabindex="-1"
        aria-label={t("prepare")}
        bind:this={question}
      >
        <p>{t(`${work.question}-question`)}</p>
        {#if work.question === "commands"}
          <button onclick={() => work.allowCommands()}>{t("commands-yes")}</button>
        {:else if work.question === "previous"}
          <button onclick={() => work.replaceSubject("replace")}>{t("previous-yes")}</button>
          <button onclick={() => work.replaceSubject("keep")}>{t("keep-subject")}</button>
        {:else}
          <button onclick={() => work.replaceSubject("keep")}>{t("keep-subject")}</button>
          <button onclick={() => work.replaceSubject("replace")}>{t("captured-yes")}</button>
        {/if}
        <button onclick={() => (work.question = null)}>{t("cancel")}</button>
      </div>
    {:else}
      <div class="actions">
        {#if !isKept}
          <button
            data-guide="subject-make"
            class={{ primary: mustMake }}
            disabled={isBusy(project) && !settings.busy}
            onclick={make}
          >
            {work.busy ? t("preparing") : t(isMade ? "prepare-again" : "prepare")}
          </button>
        {/if}
        <button
          data-guide="subject-print"
          class={{ primary: isMade && (isKept || !mustMake) }}
          disabled={!isMade || work.busy}
          onclick={() => (isPrinting = true)}
        >
          {t("print-open")}
        </button>
        {#if !isMade}<span class="muted">{t("print-first-make")}</span>{/if}
      </div>
    {/if}
  {/if}
  {#if work.done}<p role="status">{t("prepared")}</p>{/if}
  {#if letters.length > 0}
    <p class="error" role="alert">
      {t("missing-letters", {
        count: letters.length,
        letters: letters.slice(0, 20).join(", ") + (letters.length > 20 ? "…" : ""),
      })}
    </p>
  {/if}
  {#if work.strategyError}
    <ErrorText text={t("strategy-error", { error: work.strategyError })} />
  {/if}
  {#each [work.error, openError].filter(Boolean) as error (error)}
    <ErrorText text={error} />
  {/each}
  {#if work.subject && work.subject.kept.length > 0}
    <h2>{t("kept-subjects")}</h2>
    <p class="muted">{t("kept-subjects-hint")}</p>
    <ul>
      {#each work.subject.kept as kept (kept.number)}
        <li class="row">
          <span>
            {t("kept-subject", {
              number: kept.number,
              first: kept.first_sheet,
              last: kept.last_sheet,
            })}
          </span>
          <button
            aria-label={`${t("open")} : ${t("subject-number", { number: kept.number })}`}
            onclick={() => openProject(kept.directory)}>{t("open")}</button
          >
        </li>
      {/each}
    </ul>
  {/if}
  {#if isPrinting && isMade}
    <PrintView {project} close={() => (isPrinting = false)} />
  {/if}
  {#if isEditing}
    <EditorView
      {project}
      close={(isSaved) => {
        isEditing = false;
        if (isSaved) void work.load();
      }}
    />
  {/if}
  {#if work.log.length > 0}
    <details>
      <summary>{t("log")}</summary>
      <pre>{work.log.join("\n")}</pre>
    </details>
  {/if}
</section>

<style>
  section {
    display: grid;
    /* A long line of LaTeX must not make the page wider than the window. */
    grid-template-columns: minmax(0, 1fr);
    gap: 0.9rem;
    justify-items: start;
    max-width: 48rem;
    padding: 1.5rem;
  }
  ul {
    width: 100%;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .row {
    display: flex;
    gap: 1rem;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    min-height: 2.6rem;
  }
  li + li {
    border-top: 1px solid var(--border);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem 1rem;
    align-items: center;
  }
  label {
    display: flex;
    gap: 0.75rem;
    align-items: center;
  }
  input {
    width: 6rem;
    font: inherit;
    padding: 0.4rem 0.6rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    color: inherit;
    background: var(--surface);
  }
  [aria-invalid="true"] {
    border-color: var(--error);
  }
  .warning {
    color: var(--warning);
  }
  .notice:focus {
    outline: 2px solid var(--warning);
  }
  .error {
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
  details {
    width: 100%;
  }
  pre {
    max-height: 24rem;
    overflow: auto;
    font-size: 0.85rem;
  }
</style>
