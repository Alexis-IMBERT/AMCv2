<script lang="ts">
  import { onMount } from "svelte";
  import { settled } from "./changes";
  import * as core from "./core";
  import { language, t } from "./i18n.svelte";
  import { sheetName } from "./pages";

  let { project }: { project: string } = $props();

  const formats = ["ods", "csv", "pdf"] as const;
  let marks = $state<core.Marks | null>(null);
  let busy = $state<(typeof formats)[number] | "annotate" | null>(null);
  let absent = $state(false);
  let error = $state("");
  let exported = $state<core.Export | null>(null);
  let annotated = $state<core.Annotated | null>(null);
  const files = $derived(
    annotated?.sheets.filter(({ state }) => state === "written" || state === "unchanged") ?? [],
  );
  const firstFile = $derived(files[0]?.file);
  const exportedFile = $derived(exported?.file);

  async function run(what: typeof busy, action: () => Promise<unknown>) {
    busy = what;
    error = "";
    try {
      await settled();
      await action();
    } catch (reason) {
      error = String(reason);
    }
    busy = null;
  }
  const write = (format: (typeof formats)[number]) =>
    run(format, async () => {
      exported = null;
      exported = await core.exportMarks(project, format, absent, language());
    });
  const annotate = () =>
    run("annotate", async () => {
      annotated = null;
      annotated = await core.annotate(project, language());
    });
  const open = (file: string) => run(null, () => core.openResult(file));
  const show = (file: string) => run(null, () => core.showResult(file));
  function problemText({ student, copy, problem, ...details }: core.AnnotationProblem) {
    const values = { page: 0, file: "", reason: "", text: "", ...details };
    return `${t("sheet", { sheet: sheetName({ student, copy }) })} : ${t(`annotation-${problem}`, values)}`;
  }
  onMount(() =>
    run(null, async () => {
      absent = await core.exportsAbsent(project);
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
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <h2>{t("export-marks")}</h2>
  <label><input type="checkbox" bind:checked={absent} /> {t("export-absent")}</label>
  <div class="row">
    {#each formats as format (format)}
      <button disabled={busy !== null || !marks?.marks.length} onclick={() => write(format)}>
        {busy === format ? t("writing") : t(`export-${format}`)}
      </button>
    {/each}
  </div>
  {#if exported && exportedFile}
    <div class="row" role="status">
      <span class="path">{exportedFile}</span>
      <button onclick={() => open(exportedFile)}>{t("open")}</button>
      <button onclick={() => show(exportedFile)}>{t("show-file")}</button>
    </div>
    {#if exported.replaced > 0}<p class="notice">{t("export-replaced")}</p>{/if}
    {#if exported.open}<p class="notice">{t("export-open")}</p>{/if}
    {#each exported.topic_problems as problem, index (index)}<p class="error">{problem}</p>{/each}
  {/if}

  <h2>{t("annotated-sheets")}</h2>
  <p class="muted">{t("annotate-hint")}</p>
  <div class="row">
    <button disabled={busy !== null || !marks?.marks.length} onclick={annotate}>
      {busy === "annotate" ? t("annotating") : t("annotate")}
    </button>
  </div>
  {#if annotated}
    <div class="row" role="status">
      <span>{t("annotated", { count: files.length })}</span>
      {#if firstFile}
        <button onclick={() => show(firstFile)}>{t("show-file")}</button>
      {/if}
    </div>
    {#each annotated.problems as problem, index (index)}
      <p class="error">{problemText(problem)}</p>
    {/each}
    {#each annotated.topic_problems as problem, index (index)}<p class="error">{problem}</p>{/each}
    {#if annotated.former_files.length > 0}
      <p class="notice">{t("former-files", { files: annotated.former_files.join("\n") })}</p>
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
