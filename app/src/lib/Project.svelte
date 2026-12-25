<script lang="ts">
  import { onMount, untrack } from "svelte";
  import * as core from "./core";
  import { note } from "./feedback";
  import Feedback from "./Feedback.svelte";
  import Guide from "./Guide.svelte";
  import { t } from "./i18n.svelte";
  import { record } from "./journal";
  import MailView from "./Mail.svelte";
  import MarksView from "./Marks.svelte";
  import OverviewView from "./Overview.svelte";
  import PagesView from "./Pages.svelte";
  import { remember } from "./recent";
  import ResultsView from "./Results.svelte";
  import { need, steps, stepSettings, type Step, type Tab } from "./steps";
  import StepSettings from "./StepSettings.svelte";
  import StudentsView from "./Students.svelte";
  import SubjectView from "./Subject.svelte";
  import { isBusy } from "./work.svelte";

  let {
    project,
    close,
    openProject,
  }: { project: string; close: () => void; openProject: (path: string) => void } = $props();

  let tab = $state<Tab>("overview");
  let overview = $state.raw<core.Overview | null>(null);
  let error = $state("");
  /** Locked step that the user asked for. */
  let refused = $state<Step | null>(null);

  const step = $derived(tab === "overview" ? null : tab);
  const position = $derived(step ? steps.indexOf(step) : -1);
  const previous = $derived(steps[position - 1]);
  const next = $derived(steps[position + 1]);
  const groups = $derived(
    step && !(step === "subject" && overview?.kept) ? stepSettings[step] : undefined,
  );
  const reason = (step: Step | null | undefined) => {
    const missing = step && overview && need(step, overview);
    return missing ? t(`need-${missing}`) : "";
  };

  /** Only the last one is shown. */
  let last = 0;

  async function load() {
    const number = ++last;
    error = "";
    try {
      const read = await core.overview(project);
      if (number !== last) return;
      overview = read;
      if (!read.kept) remember(project);
    } catch (reason) {
      if (number === last) error = String(reason);
    }
  }
  /** After some work. What is shown stays if the project cannot be read. */
  async function refresh() {
    const number = ++last;
    try {
      const read = await core.overview(project);
      if (number === last) overview = read;
    } catch {
      // The next action tells what is wrong.
    }
  }
  function show(next: Tab) {
    if (next !== "overview" && reason(next)) {
      refused = next;
      return;
    }
    refused = null;
    tab = next;
    record({ event: "tab", name: next });
    note({ name: `tab ${next}` });
    void (next === "overview" ? load() : refresh());
  }
  onMount(load);
  let working = false;
  $effect(() => {
    const ended = working && !isBusy(project);
    working = isBusy(project);
    if (ended) untrack(() => void refresh());
  });
</script>

<div class="project">
  <header>
    <h1 title={project}>
      {overview?.name ?? project}
      {#if overview?.kept}<small>{t("subject-number", { number: overview.kept })}</small>{/if}
    </h1>
    {#if overview && !overview.outdated}
      <nav data-guide="overview-again">
        <button aria-current={tab === "overview" ? "page" : undefined} onclick={() => show("overview")}>
          {t("tab-overview")}
        </button>
        {#each steps as name, index (name)}
          <button
            aria-current={tab === name ? "page" : undefined}
            aria-disabled={reason(name) !== ""}
            title={reason(name)}
            onclick={() => show(name)}
          >
            {index + 1}. {t(`tab-${name}`)}
          </button>
        {/each}
      </nav>
    {/if}
    <div class="end">
      {#if overview && !overview.outdated}<Guide screen={tab} />{/if}
      <Feedback />
      {#if overview && !overview.outdated}<StepSettings {project} />{/if}
      <button onclick={close}>{t(overview?.kept ? "back-to-project" : "close-project")}</button>
    </div>
  </header>
  <div class="bars">
    {#if overview?.kept}
      <div class="notice" role="status">
        <span>{t("kept-warning", { number: overview.kept })}</span>
        <button class="primary" onclick={close}>{t("back-to-project")}</button>
      </div>
    {/if}
    {#if refused && reason(refused)}
      <p class="notice" role="status">
        {t("step-locked", { step: t(`tab-${refused}`), reason: reason(refused) })}
      </p>
    {/if}
    {#if step && overview && !error}
      <div class="step">
        <h2>{position + 1}. {t(`tab-${step}`)}</h2>
        {#if groups}
          {#key step}
            <!-- The other steps have it in the same place. -->
            <span data-guide="subject-settings">
              <StepSettings {project} step={{ title: t(`tab-${step}`), groups }} />
            </span>
          {/key}
        {/if}
        <div class="end">
          {#if next && reason(next)}<span class="muted" id="next-reason">{reason(next)}</span>{/if}
          <button
            disabled={reason(previous) !== ""}
            title={reason(previous)}
            onclick={() => show(previous ?? "overview")}
          >
            ‹ {t(previous ? "step-previous" : "tab-overview")}
          </button>
          {#if next}
            <button
              class="next"
              data-guide="subject-next"
              disabled={reason(next) !== ""}
              aria-describedby={reason(next) ? "next-reason" : undefined}
              onclick={() => show(next)}
            >
              {t("step-next", { step: t(`tab-${next}`) })} ›
            </button>
          {/if}
        </div>
      </div>
    {/if}
  </div>
  <main>
    {#if error}
      <div class="message">
        <p class="error" role="alert">{error}</p>
        <button onclick={load}>{t("retry")}</button>
      </div>
    {:else if !overview}
      <p class="message muted">{t("loading")}</p>
    {:else if tab === "overview"}
      <OverviewView {project} {overview} reload={load} {show} />
    {:else if tab === "subject"}
      <SubjectView
        {project}
        made={overview.summary.sheets}
        isKept={overview.kept !== null}
        {openProject}
      />
    {:else if tab === "pages"}
      <PagesView {project} />
    {:else if tab === "marks"}
      <MarksView {project} />
    {:else if tab === "students"}
      <StudentsView {project} />
    {:else if tab === "results"}
      <ResultsView {project} />
    {:else}
      <MailView {project} />
    {/if}
  </main>
</div>

<style>
  .project {
    display: grid;
    grid-template-rows: auto auto minmax(0, 1fr);
    grid-template-columns: minmax(0, 1fr);
    height: 100%;
  }
  header,
  .step {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1.5rem;
    align-items: center;
    padding: 0.6rem 1rem;
    border-bottom: 1px solid var(--border);
    background: var(--surface);
  }
  .step {
    gap: 0.5rem 0.75rem;
    padding-block: 0.4rem;
  }
  .bars > .notice {
    justify-content: space-between;
    border-radius: 0;
  }
  h1 {
    overflow: hidden;
    max-width: 18rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  h2 {
    font-size: 1.1rem;
  }
  .end {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
    margin-left: auto;
  }
  nav {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
  }
  button {
    white-space: nowrap;
  }
  nav button {
    padding-inline: 0.6rem;
    border-color: transparent;
  }
  nav button[aria-current] {
    color: var(--accent);
    background: var(--selected);
  }
  nav button[aria-disabled="true"] {
    opacity: 0.5;
  }
  .next:not(:disabled) {
    color: var(--accent);
    border-color: var(--accent);
  }
  main {
    min-height: 0;
    overflow: auto;
  }
  .message {
    display: grid;
    gap: 1rem;
    justify-items: start;
    padding: 1.5rem;
  }
</style>
