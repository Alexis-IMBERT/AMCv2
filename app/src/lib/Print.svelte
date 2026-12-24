<script lang="ts">
  import { open as choose } from "@tauri-apps/plugin-dialog";
  import { onMount, untrack } from "svelte";
  import * as core from "./core";
  import { t } from "./i18n.svelte";
  import { isBusy, printing, sides } from "./work.svelte";

  let { project }: { project: string } = $props();

  const orders = ["standard", "first", "separate"] as const;
  const work = untrack(() => printing(project));
  let error = $state("");
  const disabled = $derived(isBusy(project) || work.asking !== null);
  const range = $derived({ first: work.first ?? 0, last: work.last ?? 0, count: work.count });
  const file = $derived(work.printed?.sheets[0]?.files[0]);

  async function print(event: SubmitEvent) {
    event.preventDefault();
    if (!work.valid) return;
    if (work.printer) {
      work.asking = { kind: "print", folder: "" };
      return;
    }
    const folder = await choose({ directory: true });
    if (folder) await work.start(folder, false);
  }
  async function show(file: string) {
    error = "";
    try {
      await core.showResult(file);
    } catch (reason) {
      error = String(reason);
    }
  }
  onMount(() => work.load());
</script>

{#if work.choices && work.choices.last_sheet > 0}
  <form onsubmit={print}>
    <h2>{t("print")}</h2>
    <fieldset {disabled}>
      <label>
        {t("print-with")}
        <select bind:value={work.printer}>
          {#each work.choices.printers ?? [] as { name } (name)}<option value={name}>{name}</option>{/each}
          <option value="">{t("print-files")}</option>
        </select>
      </label>
      {#if !work.choices.printers?.length}<p class="muted">{t("print-no-printer")}</p>{/if}
      <div class="row">
        <label>
          {t("print-first")}
          <input
            type="number"
            min={work.choices.first_sheet}
            max={work.choices.last_sheet}
            bind:value={work.first}
          />
        </label>
        <label>
          {t("print-last")}
          <input
            type="number"
            min={work.choices.first_sheet}
            max={work.choices.last_sheet}
            bind:value={work.last}
          />
        </label>
      </div>
      {#if work.printer}
        <label>
          {t("print-sides")}
          <select bind:value={work.sides}>
            {#each sides as side (side)}<option value={side}>{t(`print-${side}`)}</option>{/each}
          </select>
        </label>
      {/if}
      <label>
        {t("print-answers")}
        <select bind:value={work.answerSheet}>
          {#each orders as order (order)}<option value={order}>{t(`print-answers-${order}`)}</option>{/each}
        </select>
      </label>
      <button disabled={!work.valid}>
        {work.printer ? t("print-sheets", range) : t("print-choose-folder", range)}
      </button>
    </fieldset>
    {#if work.asking}
      <div class="notice" role="alertdialog" aria-label={t("print")}>
        {#if work.asking.kind === "print"}
          <p>{t("print-question", { ...range, printer: work.printer })}</p>
          <button type="button" disabled={isBusy(project)} onclick={() => work.start("", false)}>
            {t("print")}
          </button>
        {:else}
          <p>{t("print-replace-question")}</p>
          <button
            type="button"
            disabled={isBusy(project)}
            onclick={() => work.start(work.asking?.folder ?? "", true)}
          >
            {t("print-replace")}
          </button>
        {/if}
        <button type="button" onclick={() => (work.asking = null)}>{t("cancel")}</button>
      </div>
    {/if}
    {#if work.busy}
      <div class="row">
        <progress max={work.count} value={work.progress}></progress>
        <span role="status">{t("print-progress", { done: work.progress, count: work.count })}</span>
        <button type="button" disabled={work.stopping} onclick={() => work.stop()}>{t("print-stop")}</button>
      </div>
    {/if}
    {#if work.printed}
      <div class="row" role="status">
        <span>
          {t(file ? "print-written" : "print-done", {
            count: work.printed.sheets.length,
            last: work.printed.sheets.at(-1)?.student ?? 0,
          })}
        </span>
        {#if file}<button type="button" onclick={() => show(file)}>{t("show-file")}</button>{/if}
      </div>
      {#if work.interrupted}
        <p class="notice">{t("print-stopped-by-user")}</p>
      {/if}
      {#if work.printed.stopped}
        <p class="error" role="alert">
          {t("print-stopped", {
            sheet: work.printed.stopped.student,
            error: work.printed.stopped.reason,
          })}
        </p>
      {/if}
    {/if}
    {#each [work.error, error].filter(Boolean) as message (message)}
      <p class="error" role="alert">{message}</p>
    {/each}
  </form>
{/if}

<style>
  form,
  fieldset {
    display: grid;
    gap: 0.9rem;
    justify-items: start;
    width: 100%;
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  label,
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem 1rem;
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
  .error {
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
</style>
