<script lang="ts">
  import { open as choose } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";
  import * as core from "./core";
  import { t } from "./i18n.svelte";
  import NameImage from "./NameImage.svelte";
  import { sheetName } from "./pages";
  import { search, status, toCheck } from "./students";
  import { exclusive, isBusy } from "./work.svelte";

  let { project }: { project: string } = $props();

  let content = $state<core.Students | null>(null);
  let report = $state<core.AssociationReport | null>(null);
  let working = $state(false);
  let error = $state("");
  let onlyToCheck = $state(false);
  let selected = $state("");
  let wanted = $state("");

  const busy = $derived(working || isBusy(project));
  const several = $derived(content?.several_sheets ?? false);
  const sheets = $derived(
    (content?.sheets ?? []).map((sheet) => ({
      ...sheet,
      label: sheetName(sheet),
      status: status(sheet, several),
    })),
  );
  const remaining = $derived(sheets.filter((sheet) => toCheck(sheet.status)));
  const shown = $derived(onlyToCheck ? remaining : sheets);
  // A sheet that is solved leaves the filtered list, but stays on the right.
  const current = $derived(sheets.find((sheet) => sheet.label === selected));
  const chosen = $derived(current?.manual ?? current?.automatic);
  const list = $derived(content?.list ?? null);
  const found = $derived(search(content?.students ?? [], wanted));

  async function run(action: () => Promise<core.Students>) {
    working = true;
    error = "";
    try {
      content = await action();
    } catch (reason) {
      error = String(reason);
    }
    working = false;
  }
  function change(values: Partial<core.StudentChoices>) {
    if (!content) return;
    report = null;
    const { key, code, several_sheets } = content;
    const choices = { list, key, code, severalSheets: several_sheets, ...values };
    return run(() => exclusive(project, () => core.chooseStudents(project, choices)));
  }
  async function chooseList() {
    const filters = [{ name: "CSV", extensions: ["csv", "txt", "tsv"] }];
    const list = await choose({ multiple: false, filters });
    if (list) await change({ list });
  }
  const associate = () =>
    run(async () => {
      report = null;
      report = await exclusive(project, () => core.associate(project));
      return core.students(project);
    });
  function set(target: { identifier: string | null; unknown: boolean }) {
    const sheet = current;
    if (sheet) return run(() => exclusive(project, () => core.setAssociation(project, sheet, target)));
  }
  function select(name: string) {
    selected = name;
    wanted = "";
  }
  function next() {
    const position = sheets.findIndex((sheet) => sheet.label === selected);
    const after = sheets.slice(position + 1).find((sheet) => toCheck(sheet.status));
    const sheet = after ?? remaining[0];
    if (sheet) select(sheet.label);
  }
  function problemText(problem: core.AssociationProblem) {
    const { code } = problem;
    if (problem.problem === "several_sheets") {
      return t("problem-several-sheets", { code, sheets: problem.sheets });
    }
    const sheet = sheetName(problem);
    if (problem.problem === "several_students") {
      return t("problem-several-students", { code, sheet, students: problem.students });
    }
    return t("problem-not-in-list", { code, sheet });
  }
  async function openList(list: string) {
    try {
      await core.openResult(list);
    } catch (reason) {
      error = String(reason);
    }
  }
  onMount(() => run(() => core.students(project)));
</script>

<div class="students">
  <section class="settings">
    {#if content}
      <div class="row">
        <button class={{ primary: !list }} disabled={busy} onclick={chooseList}>
          {t(list ? "change-list" : "choose-list")}
        </button>
        {#if list}
          <span class="path" title={list}>{list}</span>
          <button onclick={() => openList(list)}>{t("open")}</button>
          <button disabled={busy} onclick={() => run(() => core.students(project))}>
            {t("read-list")}
          </button>
        {:else}
          <span class="muted">{t("list-hint")}</span>
        {/if}
      </div>
      {#if content.list_error}
        <p class="error" role="alert">{t("names-error", { error: content.list_error })}</p>
      {/if}
      {#if content.columns.length > 0}
        <div class="row">
          <label>
            {t("key-column")}
            <select
              disabled={busy}
              value={content.key ?? ""}
              onchange={(event) => change({ key: event.currentTarget.value || null })}
            >
              <option value="">{t("to-choose")}</option>
              {#each content.columns as column (column.name)}
                <option
                  value={column.name}
                  disabled={column.duplicates > 0 && column.name !== content.key}
                >
                  {column.name}
                </option>
              {/each}
            </select>
          </label>
          <label>
            {t("code")}
            <select
              disabled={busy}
              value={content.code ?? ""}
              onchange={(event) => change({ code: event.currentTarget.value || null })}
            >
              <option value="">{t("to-choose")}</option>
              {#each new Set([...content.codes, ...(content.code ? [content.code] : [])]) as code (code)}
                <option value={code}>{code === "<preassoc>" ? t("code-printed") : code}</option>
              {/each}
            </select>
          </label>
          <label>
            <input
              type="checkbox"
              disabled={busy}
              checked={content.several_sheets}
              onchange={(event) => change({ severalSheets: event.currentTarget.checked })}
            />
            {t("several-sheets")}
          </label>
          <button
            class="primary"
            disabled={busy || !content.key || !content.code}
            onclick={associate}
          >
            {t("associate")}
          </button>
        </div>
        {#if content.codes.length === 0}<p class="muted">{t("no-code")}</p>{/if}
      {/if}
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if report}
      <p role="status">{t("associated", { count: report.associated })}</p>
      {#if report.problems.length > 0}
        <ul class="problems">
          {#each report.problems as problem, index (index)}<li>{problemText(problem)}</li>{/each}
        </ul>
      {/if}
    {/if}
  </section>

  {#if sheets.length > 0 && content}
    <div class="sheets">
      <aside>
        <label class="filter">
          <input type="checkbox" bind:checked={onlyToCheck} />
          {t("only-to-check", { count: remaining.length })}
        </label>
        <ul>
          {#each shown as sheet (sheet.label)}
            <li>
              <button
                aria-current={sheet.label === selected ? "true" : undefined}
                onclick={() => select(sheet.label)}
              >
                <span>{t("sheet", { sheet: sheet.label })}</span>
                {#if toCheck(sheet.status) || sheet.status === "unknown"}
                  <span class={toCheck(sheet.status) ? "check" : "muted"}>
                    {t(`student-${sheet.status}`)}
                  </span>
                {:else}
                  <span class="name">{sheet.name || (sheet.manual ?? sheet.automatic)}</span>
                {/if}
              </button>
            </li>
          {/each}
        </ul>
      </aside>
      {#if current}
        <section class="choice">
          <div class="row">
            <h2>{t("sheet", { sheet: selected })}</h2>
            <span class="muted">{t(`student-${current.status}`)}</span>
            {#if remaining.length > 0}
              <button class="next" onclick={next}>{t("next-to-check")}</button>
            {/if}
          </div>
          {#key selected}<NameImage {project} sheet={current} />{/key}
          <div class="row">
            <input type="search" placeholder={t("search")} aria-label={t("search")} bind:value={wanted} />
            <button
              disabled={busy || current.status === "unknown"}
              onclick={() => set({ identifier: null, unknown: true })}>{t("set-unknown")}</button
            >
            <button
              disabled={busy || current.manual === null}
              onclick={() => set({ identifier: null, unknown: false })}>{t("set-automatic")}</button
            >
          </div>
          <ul class="names">
            {#each found as student, index (index)}
              <li>
                <button
                  disabled={busy}
                  aria-pressed={student.identifier === chosen}
                  onclick={() => set({ identifier: student.identifier, unknown: false })}
                >
                  <span>{student.name || "–"}</span>
                  <span class="muted">{student.identifier}</span>
                </button>
              </li>
            {/each}
          </ul>
        </section>
      {:else}
        <p class="choice muted">{t("choose-sheet")}</p>
      {/if}
    </div>
  {:else if content?.key && !content.list_error}
    <p class="settings muted">{t("no-scan")}</p>
  {/if}
</div>

<style>
  .students {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    height: 100%;
  }
  .settings {
    display: grid;
    gap: 0.75rem;
    padding: 1rem 1.5rem;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem 1rem;
    align-items: center;
  }
  .path {
    overflow: hidden;
    max-width: 32rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .problems {
    max-height: 8rem;
    overflow: auto;
    color: var(--warning);
  }
  .sheets {
    display: grid;
    grid-template-columns: 20rem minmax(0, 1fr);
    min-height: 0;
    border-top: 1px solid var(--border);
  }
  aside {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-right: 1px solid var(--border);
    background: var(--surface);
  }
  .filter {
    padding: 0.75rem;
    border-bottom: 1px solid var(--border);
  }
  aside ul {
    flex: 1;
    overflow: auto;
  }
  aside button {
    display: flex;
    gap: 1rem;
    justify-content: space-between;
    width: 100%;
    border: 0;
    border-radius: 0;
    background: none;
  }
  aside button[aria-current] {
    background: var(--selected);
  }
  aside button:focus-visible {
    outline-offset: -2px;
  }
  aside button > span:first-child {
    white-space: nowrap;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .check {
    color: var(--warning);
  }
  .choice {
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
    min-height: 0;
    padding: 1rem 1.5rem;
  }
  .next {
    margin-left: auto;
  }
  input[type="search"] {
    font: inherit;
    color: inherit;
    padding: 0.4rem 0.8rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--surface);
  }
  .names {
    display: grid;
    flex: 1;
    grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr));
    gap: 0.4rem;
    align-content: start;
    overflow: auto;
    /* Room for the outline of the focused button. */
    padding: 4px;
  }
  .names button {
    display: flex;
    gap: 0.75rem;
    justify-content: space-between;
    width: 100%;
    text-align: left;
  }
  .names button[aria-pressed="true"] {
    border-color: var(--accent);
    background: var(--selected);
  }
</style>
