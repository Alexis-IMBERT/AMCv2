<script lang="ts">
  import * as core from "./core";
  import { number, t } from "./i18n.svelte";

  let {
    project,
    overview,
    reload,
  }: { project: string; overview: core.Overview; reload: () => Promise<void> } = $props();

  let busy = $state(false);
  let error = $state("");
  const summary = $derived(overview.summary);
  const values = $derived([
    ["sheets", summary.sheets],
    ["questions", summary.questions],
    ["pages-read", summary.captured_pages],
    ["scans-unrecognized", summary.failed_scans],
    ["students-associated", summary.associated],
    ["marks-computed", summary.marks],
  ] as const);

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
  <dl>
    {#each values as [label, value] (label)}
      <div>
        <dt class="muted">{t(label)}</dt>
        <dd>{number(value)}</dd>
      </div>
    {/each}
  </dl>
  <p class="muted">{overview.directory}</p>
</section>

<style>
  section {
    display: grid;
    gap: 1.25rem;
    max-width: 60rem;
    padding: 1.5rem;
  }
  dl {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(12rem, 1fr));
    gap: 0.75rem;
    margin: 0;
  }
  dl div {
    padding: 0.9rem 1rem;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
  }
  dd {
    margin: 0;
    font-size: 1.6rem;
    font-variant-numeric: tabular-nums;
  }
</style>
