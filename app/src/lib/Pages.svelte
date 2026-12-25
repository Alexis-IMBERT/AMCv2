<script lang="ts">
  import { untrack } from "svelte";
  import * as core from "./core";
  import { number, t } from "./i18n.svelte";
  import ImportScans from "./ImportScans.svelte";
  import Page from "./Page.svelte";
  import { entries, key, matches, sheetName, type Filter, type Order } from "./pages";
  import { preparation, projectSettings, scanImport } from "./work.svelte";

  let { project }: { project: string } = $props();

  // Not in a derived value, which would not follow an object that it creates.
  const scans = untrack(() => scanImport(project));
  const documents = untrack(() => preparation(project));
  const settings = untrack(() => projectSettings(project));
  const filters: Filter[] = ["all", "check", "unverified", "verified", "corrected", "missing"];
  let reading = $state.raw<core.Reading | null>(null);
  let error = $state("");
  let filter = $state<Filter>("all");
  let order = $state<Order>("sheet");
  let selected = $state<string | null>(null);

  const all = $derived(reading ? entries(reading, order) : []);
  // The page being corrected stays in the list even if it does not match anymore.
  const shown = $derived(all.filter((e) => matches(e, filter) || key(e) === selected));
  const position = $derived(shown.findIndex((entry) => key(entry) === selected));
  const current = $derived(shown[position]);

  async function load() {
    error = "";
    try {
      reading = await core.readPages(project);
    } catch (reason) {
      error = String(reason);
    }
  }
  function choose(next: Filter) {
    filter = next;
    const first = all.find((entry) => matches(entry, next));
    selected = first ? key(first) : null;
  }
  function move(step: number) {
    const next = shown[position + step];
    if (!next) return;
    selected = key(next);
    document.getElementById(`page-${selected}`)?.scrollIntoView({ block: "nearest" });
  }
  /** After a page was verified. */
  function moveToUnverified() {
    const isLeft = (entry: (typeof shown)[number]) =>
      matches(entry, "unverified") && key(entry) !== selected;
    // Those before it come last.
    const next = [...shown.slice(position + 1), ...shown.slice(0, position)].find(isLeft);
    if (next) move(shown.indexOf(next) - position);
  }
  const count = (filter: Filter) => all.filter((entry) => matches(entry, filter)).length;
  async function refresh() {
    await load();
    if (!current) choose(filter);
  }
  const versions = $derived(scans.finished + documents.finished + settings.finished);
  $effect(() => {
    void versions;
    untrack(() => void refresh());
  });
</script>

{#if error}
  <p class="message error" role="alert">{error}</p>
{:else if !reading}
  <p class="message muted">{t("loading")}</p>
{:else}
  <div class="pages">
    <aside>
      <div class="import" data-guide="pages-import">
        <ImportScans {project} />
      </div>
      <div class="filters" data-guide="pages-filters">
        {#each filters as name (name)}
          <button aria-pressed={filter === name} onclick={() => choose(name)}>
            {t(`filter-${name}`)} <span class="muted">{count(name)}</span>
          </button>
        {/each}
        <label title={t("order-hint")}>
          {t("order")}
          <select bind:value={order}>
            <option value="sheet">{t("order-sheet")}</option>
            <option value="doubt">{t("order-doubt")}</option>
          </select>
        </label>
      </div>
      <p class="progress muted" role="status">
        {t("verified-count", {
          done: count("verified"),
          count: count("verified") + count("unverified"),
        })}
      </p>
      <ul data-guide="pages-list">
        {#each shown as entry (key(entry))}
          <li id={`page-${key(entry)}`}>
            <button
              aria-current={key(entry) === selected ? "true" : undefined}
              onclick={() => (selected = key(entry))}
            >
              <span>
                {t("sheet", { sheet: sheetName(entry) })}, {t("page", { page: entry.page })}
                {#if entry.sensitivity !== null || entry.error !== null}
                  <small>
                    {#if entry.sensitivity !== null}
                      <span
                        class={{ high: entry.sensitivity > reading.sensitivity_limit }}
                        title={t("sensitivity-hint", { limit: number(reading.sensitivity_limit) })}
                        >{t("sensitivity", { value: number(Math.max(0, entry.sensitivity), 1) })}</span
                      >
                    {/if}
                    {#if entry.error !== null}
                      <span
                        class={{ high: entry.error > reading.error_limit }}
                        title={t("marks-error-hint", { limit: number(reading.error_limit) })}
                        >{t("marks-error", { value: number(entry.error, 1) })}</span
                      >
                    {/if}
                  </small>
                {/if}
              </span>
              {#if entry.verified}
                <span class="state verified">✓ {t("state-verified")}</span>
              {:else if entry.status}
                <span class={["state", entry.status]}>{t(`state-${entry.status}`)}</span>
              {/if}
            </button>
          </li>
        {:else}
          <li class="message muted">{t("no-page")}</li>
        {/each}
      </ul>
      {#if reading.unrecognized.length > 0}
        <details>
          <summary>{t("unrecognized-title", { count: reading.unrecognized.length })}</summary>
          <ul>
            {#each reading.unrecognized as scan (scan)}
              <li class="file" title={scan}>{scan.split(/[\\/]/).at(-1)}</li>
            {/each}
          </ul>
        </details>
      {/if}
    </aside>
    {#if current}
      <!-- An import or a new subject may replace the page that is shown. -->
      {#key `${selected} ${versions}`}
        <Page
          {project}
          page={current}
          changed={load}
          previous={position > 0 ? () => move(-1) : undefined}
          next={position < shown.length - 1 ? () => move(1) : undefined}
          verified={moveToUnverified}
        />
      {/key}
    {:else}
      <p class="message muted">{t(all.length > 0 ? "choose-page" : "no-scan")}</p>
    {/if}
  </div>
{/if}

<style>
  .message {
    padding: 1.5rem;
  }
  .import {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    align-items: start;
    padding: 0.75rem 0.75rem 0;
  }
  .pages {
    display: grid;
    grid-template-columns: 20rem minmax(0, 1fr);
    height: 100%;
  }
  aside {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-right: 1px solid var(--border);
    background: var(--surface);
  }
  .filters {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.4rem;
    padding: 0.75rem;
    border-bottom: 1px solid var(--border);
  }
  .filters button {
    padding-inline: 0.4rem;
    white-space: nowrap;
  }
  .filters button[aria-pressed="true"] {
    color: var(--accent);
    border-color: var(--accent);
    background: var(--selected);
  }
  .filters label {
    display: flex;
    grid-column: 1 / -1;
    gap: 0.6rem;
    align-items: center;
  }
  select {
    flex: 1;
    min-width: 0;
  }
  small {
    display: flex;
    gap: 0.75rem;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  small .high {
    font-weight: 600;
    color: var(--warning);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  aside > ul {
    flex: 1;
    overflow: auto;
  }
  aside > ul button {
    display: flex;
    gap: 0.5rem;
    align-items: start;
    justify-content: space-between;
    width: 100%;
    text-align: left;
    border: 0;
    border-radius: 0;
    background: none;
  }
  aside > ul button[aria-current] {
    background: var(--selected);
  }
  aside > ul button:focus-visible {
    outline-offset: -2px;
  }
  .state {
    color: var(--muted);
  }
  .progress {
    padding: 0.4rem 0.75rem;
    border-bottom: 1px solid var(--border);
  }
  .state.verified {
    color: var(--accent);
  }
  .state.doubtful {
    color: var(--warning);
  }
  .state.missing {
    color: var(--error);
  }
  details {
    max-height: 40%;
    padding: 0.75rem;
    overflow: auto;
    border-top: 1px solid var(--border);
  }
  .file {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
