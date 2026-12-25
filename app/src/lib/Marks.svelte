<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { settled } from "./changes";
  import * as core from "./core";
  import ErrorText from "./ErrorText.svelte";
  import { number, t } from "./i18n.svelte";
  import { sheetName } from "./pages";
  import Rounding from "./Rounding.svelte";
  import { exclusive, isBusy } from "./work.svelte";

  let { project }: { project: string } = $props();

  let result = $state<core.Marks | null>(null);
  let busy = $state<"marks" | "strategy" | null>(null);
  let error = $state("");
  let isMade = $state(true);
  const marks = $derived(result?.marks ?? []);
  const average = $derived(marks.reduce((sum, mark) => sum + mark.mark, 0) / marks.length);

  /** Only the last one is shown. */
  let last = 0;

  /** Whether to ask if the current source is the one that made the sheets. */
  let isMissing = $state(false);
  /** Tells which source made the sheets, when it is not the current one. */
  function strategyError(message: string) {
    for (const kind of ["other-source", "missing-source"]) {
      const start = `${kind}:`;
      if (!message.startsWith(start)) continue;
      isMissing = kind === "missing-source";
      return t(`${kind}-error`, { name: message.slice(start.length) || "?" });
    }
    return message;
  }

  async function run(what: typeof busy, action: (project: string) => Promise<core.Marks>) {
    const number = ++last;
    busy = what;
    error = "";
    isMissing = false;
    try {
      await settled();
      const work = () => action(project);
      // Reading the marks changes nothing.
      const marks = await (action === core.marks ? work() : exclusive(project, work));
      if (number === last) result = marks;
    } catch (reason) {
      if (number === last) error = strategyError(String(reason));
    } finally {
      if (number === last) busy = null;
    }
  }
  async function load() {
    void run("marks", core.marks);
    try {
      isMade = (await core.overview(project)).summary.sheets > 0;
    } catch {
      // The core tells what is missing.
      isMade = true;
    }
  }
  onMount(load);
  // Work that began before this tab was shown may change the marks.
  let working = false;
  $effect(() => {
    const ended = working && !isBusy(project);
    working = isBusy(project);
    if (ended && untrack(() => busy) === null) void load();
  });
</script>

<section>
  <div class="actions">
    <button
      class="primary"
      data-guide="marks-compute"
      disabled={!isMade || busy !== null || isBusy(project)}
      onclick={() => run("marks", core.computeMarks)}
    >
      {busy === "marks" ? t("computing") : t("compute-marks")}
    </button>
    <button
      disabled={!isMade || busy !== null || isBusy(project)}
      data-guide="marks-strategy"
      aria-describedby="strategy-hint"
      onclick={() => run("strategy", (name) => core.updateStrategy(name))}
    >
      {busy === "strategy" ? t("preparing") : t("read-strategy")}
    </button>
    {#if marks.length > 0}
      <span>{t("average", { count: marks.length, average: number(average) })}</span>
    {/if}
  </div>
  <div class="actions" data-guide="marks-rounding">
    <!-- The marks follow this choice at once. -->
    <Rounding
      {project}
      changed={() => {
        if (marks.length > 0) void run("marks", core.computeMarks);
      }}
    />
  </div>
  <p class="muted" id="strategy-hint">{t("read-strategy-hint")}</p>
  {#if !isMade}<p class="notice">{t("marks-no-subject")}</p>{/if}
  {#if result?.check_error}
    <p class="notice">{t("marks-unchecked", { error: result.check_error })}</p>
  {/if}
  {#if result?.outdated}<p class="notice">{t("marks-stale")}</p>{/if}
  {#if error}<div id="marks-error"><ErrorText text={error} /></div>{/if}
  {#if isMissing}
    <button
      aria-describedby="marks-error"
      disabled={busy !== null || isBusy(project)}
      onclick={() => run("strategy", (name) => core.updateStrategy(name, true))}
      >{t("missing-source-yes")}</button
    >
  {/if}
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
    grid-template-columns: minmax(0, 1fr);
    gap: 1rem;
    max-width: 60rem;
    padding: 1.5rem;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem 1rem;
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
