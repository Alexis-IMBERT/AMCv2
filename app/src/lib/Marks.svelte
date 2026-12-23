<script lang="ts">
  import { onMount } from "svelte";
  import { settled } from "./changes";
  import * as core from "./core";
  import { number, t } from "./i18n.svelte";
  import { sheetName } from "./pages";

  let { project }: { project: string } = $props();

  let result = $state<core.Marks | null>(null);
  let busy = $state<"marks" | "strategy" | null>(null);
  let error = $state("");
  const marks = $derived(result?.marks ?? []);
  const average = $derived(marks.reduce((sum, mark) => sum + mark.mark, 0) / marks.length);

  async function run(what: typeof busy, action: (project: string) => Promise<core.Marks>) {
    busy = what;
    error = "";
    try {
      await settled();
      result = await action(project);
    } catch (reason) {
      error = String(reason);
    } finally {
      busy = null;
    }
  }
  onMount(() => run("marks", core.marks));
</script>

<section>
  <div class="actions">
    <button class="primary" disabled={busy !== null} onclick={() => run("marks", core.computeMarks)}>
      {busy === "marks" ? t("computing") : t("compute-marks")}
    </button>
    <button
      disabled={busy !== null}
      aria-describedby="strategy-hint"
      onclick={() => run("strategy", core.updateStrategy)}
    >
      {busy === "strategy" ? t("preparing") : t("read-strategy")}
    </button>
    {#if marks.length > 0}
      <span>{t("average", { count: marks.length, average: number(average) })}</span>
    {/if}
  </div>
  <p class="muted" id="strategy-hint">{t("read-strategy-hint")}</p>
  {#if result?.check_error}
    <p class="notice">{t("marks-unchecked", { error: result.check_error })}</p>
  {/if}
  {#if result?.outdated}<p class="notice">{t("marks-stale")}</p>{/if}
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
