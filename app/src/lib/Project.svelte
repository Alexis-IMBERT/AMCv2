<script lang="ts">
  import { onMount } from "svelte";
  import * as core from "./core";
  import { note } from "./feedback";
  import Feedback from "./Feedback.svelte";
  import { t } from "./i18n.svelte";
  import { record } from "./journal";
  import MailView from "./Mail.svelte";
  import MarksView from "./Marks.svelte";
  import OverviewView from "./Overview.svelte";
  import PagesView from "./Pages.svelte";
  import { remember } from "./recent";
  import ResultsView from "./Results.svelte";
  import StepSettings from "./StepSettings.svelte";
  import StudentsView from "./Students.svelte";
  import SubjectView from "./Subject.svelte";

  let {
    project,
    close,
    openProject,
  }: { project: string; close: () => void; openProject: (path: string) => void } = $props();

  const tabs = ["overview", "subject", "pages", "marks", "students", "results", "mail"] as const;
  let tab = $state<(typeof tabs)[number]>("overview");
  let overview = $state<core.Overview | null>(null);
  let error = $state("");

  async function load() {
    error = "";
    try {
      overview = await core.overview(project);
      if (!overview.kept) remember(project);
    } catch (reason) {
      error = String(reason);
    }
  }
  function show(next: (typeof tabs)[number]) {
    tab = next;
    record({ event: "tab", name: next });
    note({ name: `tab ${next}` });
    if (next === "overview") void load();
  }
  onMount(load);
</script>

<div class="project">
  <header>
    <h1 title={project}>
      {overview?.name ?? project}
      {#if overview?.kept}<small>{t("subject-number", { number: overview.kept })}</small>{/if}
    </h1>
    {#if overview && !overview.outdated}
      <nav>
        {#each tabs as name (name)}
          <button aria-current={tab === name ? "page" : undefined} onclick={() => show(name)}>
            {t(`tab-${name}`)}
          </button>
        {/each}
      </nav>
    {/if}
    <div class="end">
      <Feedback />
      {#if overview && !overview.outdated}<StepSettings {project} />{/if}
      <button onclick={close}>{t(overview?.kept ? "back-to-project" : "close-project")}</button>
    </div>
  </header>
  <main>
    {#if error}
      <div class="message">
        <p class="error" role="alert">{error}</p>
        <button onclick={load}>{t("retry")}</button>
      </div>
    {:else if !overview}
      <p class="message muted">{t("loading")}</p>
    {:else if tab === "overview"}
      <OverviewView {project} {overview} reload={load} />
    {:else if tab === "subject"}
      <SubjectView {project} isKept={overview.kept !== null} {openProject} />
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
    grid-template-rows: auto minmax(0, 1fr);
    height: 100%;
  }
  header {
    display: flex;
    gap: 1.5rem;
    align-items: center;
    padding: 0.6rem 1rem;
    border-bottom: 1px solid var(--border);
    background: var(--surface);
  }
  h1 {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .end {
    display: flex;
    gap: 0.5rem;
    margin-left: auto;
  }
  nav {
    display: flex;
    gap: 0.25rem;
  }
  nav button {
    white-space: nowrap;
    border-color: transparent;
  }
  nav button[aria-current] {
    color: var(--accent);
    background: var(--selected);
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
