<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { settled } from "./changes";
  import * as core from "./core";
  import { t } from "./i18n.svelte";
  import { sheetName } from "./pages";
  import { files, isBusy } from "./work.svelte";

  let { project }: { project: string } = $props();

  const formats = ["ods", "csv", "pdf"] as const;
  const work = untrack(() => files(project));
  let marks = $state.raw<core.Marks | null>(null);
  let absent = $state(false);
  let error = $state("");
  const disabled = $derived(isBusy(project) || !marks?.marks.length);
  const sheets = $derived(
    work.annotated?.sheets.filter(({ state }) => state === "written" || state === "unchanged") ??
      [],
  );
  const firstFile = $derived(sheets[0]?.file);
  const exportedFile = $derived(work.exported?.file);

  async function run(action: () => Promise<void>) {
    error = "";
    try {
      await action();
    } catch (reason) {
      error = String(reason);
    }
  }
  const open = (file: string) => run(() => core.openResult(file));
  const show = (file: string) => run(() => core.showResult(file));
  function problemText({ student, copy, problem, ...details }: core.AnnotationProblem) {
    const values = { page: 0, file: "", reason: "", text: "", ...details };
    return `${t("sheet", { sheet: sheetName({ student, copy }) })} : ${t(`annotation-${problem}`, values)}`;
  }
  onMount(() =>
    run(async () => {
      absent = await core.exportsAbsent(project);
      await settled();
      marks = await core.marks(project);
    }),
  );
</script>

<section>
  {#if marks?.check_error}
    <p class="notice">{t("marks-unchecked", { error: marks.check_error })}</p>
  {/if}
  {#if marks?.outdated}<p class="notice">{t("marks-stale")}</p>{/if}
  {#if marks?.marks.length === 0}<p class="notice">{t("no-mark")}</p>{/if}
  {#each [error, work.error].filter(Boolean) as message (message)}
    <p class="error" role="alert">{message}</p>
  {/each}

  <h2>{t("export-marks")}</h2>
  <label><input type="checkbox" bind:checked={absent} /> {t("export-absent")}</label>
  <div class="row">
    {#each formats as format (format)}
      <button {disabled} onclick={() => work.export(format, absent)}>
        {work.busy === format ? t("writing") : t(`export-${format}`)}
      </button>
    {/each}
  </div>
  {#if work.exported && exportedFile}
    <div class="row" role="status">
      <span class="path">{exportedFile}</span>
      <button onclick={() => open(exportedFile)}>{t("open")}</button>
      <button onclick={() => show(exportedFile)}>{t("show-file")}</button>
    </div>
    {#if work.exported.replaced > 0}<p class="notice">{t("export-replaced")}</p>{/if}
    {#if work.exported.open}<p class="notice">{t("export-open")}</p>{/if}
    {#each work.exported.topic_problems as problem, index (index)}<p class="error">{problem}</p>{/each}
  {/if}

  <h2>{t("annotated-sheets")}</h2>
  <p class="muted">{t("annotate-hint")}</p>
  <div class="row">
    <button {disabled} onclick={() => work.annotate()}>
      {work.busy === "annotate" ? t("annotating") : t("annotate")}
    </button>
  </div>
  {#if work.annotated}
    <div class="row" role="status">
      <span>{t("annotated", { count: sheets.length })}</span>
      {#if firstFile}
        <button onclick={() => show(firstFile)}>{t("show-file")}</button>
      {/if}
    </div>
    {#each work.annotated.problems as problem, index (index)}
      <p class="error">{problemText(problem)}</p>
    {/each}
    {#each work.annotated.topic_problems as problem, index (index)}<p class="error">{problem}</p>{/each}
    {#if work.annotated.former_files.length > 0}
      <p class="notice">{t("former-files", { files: work.annotated.former_files.join("\n") })}</p>
    {/if}
  {/if}
</section>

<style>
  section {
    display: grid;
    gap: 0.9rem;
    max-width: 60rem;
    padding: 1.5rem;
  }
  h2:not(:first-child) {
    margin-top: 0.75rem;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem 1rem;
    align-items: center;
  }
  .path,
  .error,
  .notice {
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
</style>
