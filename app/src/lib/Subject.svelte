<script lang="ts">
  import { onMount, untrack } from "svelte";
  import * as core from "./core";
  import ErrorText from "./ErrorText.svelte";
  import { t } from "./i18n.svelte";
  import PrintView from "./Print.svelte";
  import StepSettings from "./StepSettings.svelte";
  import { isBusy, preparation } from "./work.svelte";

  let {
    project,
    isKept,
    openProject,
  }: { project: string; isKept: boolean; openProject: (path: string) => void } = $props();

  const work = untrack(() => preparation(project));
  const letters = $derived(work.subject?.missing_letters ?? []);
  let openError = $state("");
  let isPrinting = $state(false);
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
  onMount(() => work.load());
</script>

<section>
  {#if work.subject}
    <h2>{t("source")}</h2>
    <div class="row">
      <span class="path">{work.subject.source}</span>
      <button onclick={() => open(null)}>{t("open-source")}</button>
    </div>
    <p class="muted">{t("sheets-count", { count: work.subject.sheets })}</p>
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
    <div class="actions">
      {#if !isKept}
        <button
          class={{ primary: !isMade || work.subject.outdated }}
          disabled={isBusy(project) || work.question !== null}
          onclick={() => work.start()}
        >
          {work.busy ? t("preparing") : t(isMade ? "prepare-again" : "prepare")}
        </button>
      {/if}
      <button
        class={{ primary: isMade && (isKept || !work.subject.outdated) }}
        disabled={!isMade || work.busy}
        onclick={() => (isPrinting = true)}
      >
        {t("print-open")}
      </button>
      {#if !isMade}<span class="muted">{t("print-first-make")}</span>{/if}
      {#if !isKept}<StepSettings {project} groups={["subject"]} />{/if}
    </div>
  {/if}
  {#if work.question}
    <div class="notice" role="alertdialog" aria-label={t("prepare")}>
      <p>{t(`${work.question}-question`)}</p>
      {#if work.question === "commands"}
        <button onclick={() => work.allowCommands()}>{t("commands-yes")}</button>
      {:else}
        <button onclick={() => work.replaceSubject("keep")}>{t("keep-subject")}</button>
        <button onclick={() => work.replaceSubject("replace")}>{t(`${work.question}-yes`)}</button>
      {/if}
      <button onclick={() => (work.question = null)}>{t("cancel")}</button>
    </div>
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
  .path,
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
