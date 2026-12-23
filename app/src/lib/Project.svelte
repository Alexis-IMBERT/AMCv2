<script lang="ts">
  import { onMount } from "svelte";
  import * as core from "./core";
  import { t } from "./i18n.svelte";
  import MarksView from "./Marks.svelte";
  import OverviewView from "./Overview.svelte";
  import PagesView from "./Pages.svelte";
  import { remember } from "./recent";

  let { project, close }: { project: string; close: () => void } = $props();

  const tabs = ["overview", "pages", "marks"] as const;
  let tab = $state<(typeof tabs)[number]>("overview");
  let overview = $state<core.Overview | null>(null);
  let error = $state("");
  /** Whether boxes were corrected since the marks were computed. */
  let stale = $state(false);

  async function load() {
    error = "";
    try {
      overview = await core.overview(project);
      remember(project);
    } catch (reason) {
      error = String(reason);
    }
  }
  function show(next: (typeof tabs)[number]) {
    tab = next;
    if (next === "overview") void load();
  }
  onMount(load);
</script>

<div class="project">
  <header>
    <h1 title={project}>{overview?.name ?? project}</h1>
    {#if overview && !overview.outdated}
      <nav>
        {#each tabs as name (name)}
          <button aria-current={tab === name ? "page" : undefined} onclick={() => show(name)}>
            {t(`tab-${name}`)}
          </button>
        {/each}
      </nav>
    {/if}
    <button onclick={close}>{t("close-project")}</button>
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
    {:else if tab === "pages"}
      <PagesView {project} corrected={() => (stale = true)} />
    {:else}
      <MarksView {project} {stale} computed={() => (stale = false)} />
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
  header > button {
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
