<script lang="ts">
  import { onMount } from "svelte";
  import * as core from "./core";
  import { number, t } from "./i18n.svelte";
  import { sheetName } from "./pages";

  let {
    project,
    stale,
    computed,
  }: { project: string; stale: boolean; computed: () => void } = $props();

  let result = $state<core.Marks | null>(null);
  let busy = $state(false);
  let error = $state("");
  const marks = $derived(result?.marks ?? []);
  const average = $derived(marks.reduce((sum, mark) => sum + mark.mark, 0) / marks.length);

  async function run(action: (project: string) => Promise<core.Marks>) {
    busy = true;
    error = "";
    try {
      result = await action(project);
    } catch (reason) {
      error = String(reason);
    } finally {
      busy = false;
    }
  }
  async function compute() {
    await run(core.computeMarks);
    if (!error) computed();
  }
  onMount(() => run(core.marks));
</script>

<section>
  <div class="actions">
    <button class="primary" disabled={busy} onclick={compute}>
      {busy ? t("computing") : t("compute-marks")}
    </button>
    {#if marks.length > 0}
      <span>{t("average", { count: marks.length, average: number(average) })}</span>
    {/if}
  </div>
  {#if stale}<p class="notice">{t("marks-stale")}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if result?.names_error}
    <p class="notice">{t("names-error", { error: result.names_error })}</p>
  {/if}
  {#if marks.length > 0}
    <table>
      <thead>
        <tr>
          <th>{t("sheet-number")}</th>
          <th>{t("student")}</th>
          <th class="number">{t("score")}</th>
          <th class="number">{t("mark")}</th>
        </tr>
      </thead>
      <tbody>
        {#each marks as mark (sheetName(mark))}
          <tr>
            <td>{sheetName(mark)}</td>
            <td>{mark.name ?? "–"}</td>
            <td class="number">{number(mark.total)} / {number(mark.maximum)}</td>
            <td class="number"><strong>{number(mark.mark)}</strong></td>
          </tr>
        {/each}
      </tbody>
    </table>
  {:else if result}
    <p class="muted">{t("no-mark")}</p>
  {/if}
</section>

<style>
  section {
    display: grid;
    gap: 1rem;
    max-width: 60rem;
    padding: 1.5rem;
  }
  .actions {
    display: flex;
    gap: 1rem;
    align-items: center;
  }
  table {
    border-collapse: collapse;
    background: var(--surface);
  }
  th,
  td {
    padding: 0.45rem 0.8rem;
    border: 1px solid var(--border);
    text-align: left;
  }
  .number {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
</style>
