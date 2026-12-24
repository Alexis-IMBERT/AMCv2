<script lang="ts">
  import { untrack } from "svelte";
  import { settled } from "./changes";
  import * as core from "./core";
  import { t } from "./i18n.svelte";
  import { sheetName } from "./pages";
  import { namesStudents } from "./settings";
  import StepSettings from "./StepSettings.svelte";
  import { files, isBusy, projectSettings } from "./work.svelte";

  let { project }: { project: string } = $props();

  const formats = ["ods", "csv", "pdf"] as const;
  const work = untrack(() => files(project));
  const settings = untrack(() => projectSettings(project));
  let marks = $state.raw<core.Marks | null>(null);
  let absent = $state(false);
  /** Annotated sheets that are already there. */
  let existing = $state(0);
  let asking = $state(false);
  const usual = "(N)-(ID)";
  const model = $derived(settings.stored?.values["modele_regroupement"] ?? "");
  const isSingle = $derived(settings.stored?.values["regroupement_type"] === "ALL");
  let error = $state("");
  const disabled = $derived(isBusy(project) || !marks?.marks.length);
  const unnamed = $derived(marks?.marks.filter(({ name }) => name === null).length ?? 0);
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
  async function annotate() {
    asking = false;
    await work.annotate();
    await run(async () => void (existing = await core.annotatedCount(project)));
  }
  const nameStudents = () => {
    settings.set("modele_regroupement", usual);
    return settings.save();
  };
  const open = (file: string) => run(() => core.openResult(file));
  const show = (file: string) => run(() => core.showResult(file));
  function problemText({ student, copy, problem, ...details }: core.AnnotationProblem) {
    const values = { page: 0, file: "", reason: "", text: "", ...details };
    return `${t("sheet", { sheet: sheetName({ student, copy }) })} : ${t(`annotation-${problem}`, values)}`;
  }
  const load = () =>
    run(async () => {
      absent = await core.exportsAbsent(project);
      existing = await core.annotatedCount(project);
      if (!settings.stored) await settings.load();
      await settled();
      marks = await core.marks(project);
    });
  $effect(() => {
    void settings.finished;
    untrack(() => void load());
  });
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

  <div><StepSettings {project} groups={["export", "annotation"]} /></div>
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
    <button
      disabled={disabled || asking}
      onclick={() => (existing > 0 ? (asking = true) : annotate())}
    >
      {work.busy === "annotate" ? t("annotating") : t("annotate")}
    </button>
    {#if !isSingle && settings.stored}
      <span class="muted">{t("file-names", { model: model.trim() || usual })}</span>
    {/if}
  </div>
  {#if asking}
    <div class="notice" role="alertdialog" aria-label={t("annotate")}>
      <p>{t("annotate-question", { count: existing })}</p>
      <button {disabled} onclick={annotate}>{t("annotate-yes")}</button>
      <button onclick={() => (asking = false)}>{t("cancel")}</button>
    </div>
  {/if}
  {#if unnamed && !isSingle}<p class="notice">{t("sheets-unnamed", { count: unnamed })}</p>{/if}
  {#if settings.stored && !isSingle && !namesStudents(model)}
    <div class="notice">
      <p>{t("names-missing", { model })}</p>
      <button {disabled} onclick={nameStudents}>{t("names-add", { model: usual })}</button>
    </div>
  {/if}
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
