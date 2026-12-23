<script lang="ts">
  import { onMount } from "svelte";
  import * as core from "./core";
  import { t } from "./i18n.svelte";

  let { project }: { project: string } = $props();

  /** The end of the output is what explains an error. */
  const LINES = 400;
  let subject = $state<core.Subject | null>(null);
  let busy = $state(false);
  let done = $state(false);
  let error = $state("");
  let question = $state<"commands" | "captured" | null>(null);
  let choices = { allowCommands: false, eraseCaptures: false };
  let log = $state.raw<string[]>([]);

  async function load() {
    try {
      subject = await core.subject(project);
    } catch (reason) {
      error = String(reason);
    }
  }
  function start() {
    choices = { allowCommands: false, eraseCaptures: false };
    return prepare();
  }
  function accept() {
    if (question === "commands") choices.allowCommands = true;
    if (question === "captured") choices.eraseCaptures = true;
    return prepare();
  }
  async function prepare() {
    busy = true;
    done = false;
    question = null;
    error = "";
    log = [];
    try {
      subject = await core.prepare(project, choices, (line) => {
        log = [...log.slice(1 - LINES), line];
      });
      done = true;
    } catch (reason) {
      const { code, message } = core.failure(reason);
      if (code === "commands" || code === "captured") question = code;
      else error = message;
    }
    busy = false;
  }
  async function open(document: number | null) {
    error = "";
    try {
      await core.openDocument(project, document);
    } catch (reason) {
      error = String(reason);
    }
  }
  onMount(load);
</script>

<section>
  {#if subject}
    <h2>{t("source")}</h2>
    <div class="row">
      <span class="path">{subject.source}</span>
      <button onclick={() => open(null)}>{t("open-source")}</button>
    </div>
    <p class="muted">{t("sheets-count", { count: subject.sheets })}</p>
    <h2>{t("documents")}</h2>
    <ul>
      {#each subject.documents as document, index (document.kind)}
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
    <button class="primary" disabled={busy || question !== null} onclick={start}>
      {busy ? t("preparing") : t("prepare")}
    </button>
  {/if}
  {#if question}
    <div class="notice" role="alertdialog" aria-label={t("prepare")}>
      <p>{t(`${question}-question`)}</p>
      <button onclick={accept}>{t(`${question}-yes`)}</button>
      <button onclick={() => (question = null)}>{t("cancel")}</button>
    </div>
  {/if}
  {#if done}<p role="status">{t("prepared")}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if log.length > 0}
    <details>
      <summary>{t("log")}</summary>
      <pre>{log.join("\n")}</pre>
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
