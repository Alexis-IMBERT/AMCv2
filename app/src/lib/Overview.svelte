<script lang="ts">
  import * as core from "./core";
  import { t } from "./i18n.svelte";
  import { entries, matches } from "./pages";
  import { isDone, need, nextStep, steps, type Step } from "./steps";

  let {
    project,
    overview,
    reload,
    show,
  }: {
    project: string;
    overview: core.Overview;
    reload: () => Promise<void>;
    show: (step: Step) => void;
  } = $props();

  let busy = $state(false);
  let error = $state("");
  const next = $derived(nextStep(overview));
  /** Pages whose reading is uncertain, and that nobody looked at. */
  let doubtful = $state(0);
  let marksOutdated = $state(false);

  function detail(step: Step): string {
    const { sheets, questions, captured_pages, failed_scans, marks, associated } = overview.summary;
    switch (step) {
      case "subject":
        return t("overview-subject", { sheets, questions });
      case "pages": {
        const read = t("overview-pages", { count: captured_pages });
        return failed_scans > 0
          ? `${read}, ${t("overview-unrecognized", { count: failed_scans })}`
          : read;
      }
      case "marks":
        return t("overview-marks", { count: marks });
      case "students":
        return t("overview-students", { count: associated });
      case "results":
        return t("overview-results", { count: overview.annotated });
      case "mail":
        return t("overview-mail", { count: overview.sent });
    }
  }
  const warning = (step: Step) =>
    step === "pages" && doubtful > 0
      ? t("overview-doubtful", { count: doubtful })
      : step === "marks" && marksOutdated
        ? t("marks-stale")
        : "";

  $effect(() => {
    const { outdated, summary } = overview;
    let isOld = false;
    doubtful = 0;
    marksOutdated = false;
    // These steps tell the errors.
    const ignore = () => undefined;
    if (!outdated && summary.captured_pages > 0) {
      core.readPages(project).then((reading) => {
        if (!isOld) doubtful = entries(reading).filter((entry) => matches(entry, "check")).length;
      }, ignore);
      if (summary.marks > 0) {
        core.marks(project).then((marks) => {
          if (!isOld) marksOutdated = marks.outdated;
        }, ignore);
      }
    }
    return () => (isOld = true);
  });

  async function upgrade() {
    busy = true;
    error = "";
    try {
      await core.upgrade(project);
      await reload();
    } catch (reason) {
      error = String(reason);
    } finally {
      busy = false;
    }
  }
</script>

<section>
  {#if overview.outdated}
    <div class="notice">
      <p>{t("outdated")}</p>
      <button class="primary" disabled={busy} onclick={upgrade}>{t("upgrade")}</button>
    </div>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if !overview.outdated}
    <ol data-guide="overview-steps">
      {#each steps as step, index (step)}
        <li class={{ next: step === next }} data-guide={step === next ? "overview-next" : undefined}>
          <span class={["number", { done: isDone(step, overview) }]} aria-hidden="true">
            {isDone(step, overview) ? "✓" : index + 1}
          </span>
          <div class="text">
            <h2>{t(`tab-${step}`)}</h2>
            {#if need(step, overview)}
              <p class="muted">{t(`need-${need(step, overview)}`)}</p>
            {:else}
              <p class="muted">{isDone(step, overview) ? detail(step) : t(`todo-${step}`)}</p>
            {/if}
            {#if warning(step)}<p class="warning">{warning(step)}</p>{/if}
          </div>
          <button
            class={{ primary: step === next }}
            disabled={need(step, overview) !== null}
            aria-label={`${t(step === next ? "step-do" : "open")} : ${t(`tab-${step}`)}`}
            onclick={() => show(step)}
          >
            {t(step === next ? "step-do" : "open")}
          </button>
        </li>
      {/each}
    </ol>
  {/if}
  <p class="muted">{overview.directory}</p>
</section>

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 1.25rem;
    max-width: 60rem;
    padding: 1.5rem;
  }
  ol {
    display: grid;
    gap: 0.6rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    gap: 1rem;
    align-items: center;
    padding: 0.8rem 1rem;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
  }
  li.next {
    border-color: var(--accent);
  }
  .number {
    display: grid;
    flex: none;
    place-items: center;
    width: 2rem;
    height: 2rem;
    border: 1px solid var(--border);
    border-radius: 50%;
  }
  .number.done {
    color: var(--on-accent);
    border-color: var(--accent);
    background: var(--accent);
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .warning {
    color: var(--warning);
  }
  .muted {
    overflow-wrap: anywhere;
  }
</style>
