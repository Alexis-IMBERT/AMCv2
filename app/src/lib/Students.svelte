<script lang="ts">
  import { open as choose } from "@tauri-apps/plugin-dialog";
  import { tick, untrack } from "svelte";
  import * as core from "./core";
  import { t } from "./i18n.svelte";
  import NameImage from "./NameImage.svelte";
  import { sheetName } from "./pages";
  import { search, status, toCheck } from "./students";
  import { exclusive, isBusy, projectSettings } from "./work.svelte";

  let { project }: { project: string } = $props();

  const settings = untrack(() => projectSettings(project));
  let content = $state<core.Students | null>(null);
  let report = $state<core.AssociationReport | null>(null);
  let refused = $state<{ choices: core.StudentChoices; reason: core.AssociationConflict } | null>(null);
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

  async function run(action: () => Promise<core.Students | null>) {
    working = true;
    error = "";
    refused = null;
    try {
      content = (await action()) ?? content;
    } catch (reason) {
      error = String(reason);
    }
    working = false;
  }
  function store(choices: core.StudentChoices, keep: boolean | null) {
    return run(async () => {
      const result = await exclusive(project, () => core.chooseStudents(project, choices, keep));
      if (!("conflict" in result)) return result;
      refused = { choices, reason: result };
      return null;
    });
  }
  async function change(values: Partial<core.StudentChoices>) {
    if (!content) return;
    report = null;
    const { key, code, several_sheets } = content;
    await store({ list, key, code, severalSheets: several_sheets, ...values }, null);
  }
  /** Changes an option from its field, which shows the stored value again if the
   * change is refused. */
  async function changeSelect(field: HTMLSelectElement, name: "key" | "code") {
    await change({ [name]: field.value || null });
    field.value = content?.[name] ?? "";
  }
  async function changeSeveral(field: HTMLInputElement) {
    await change({ severalSheets: field.checked });
    field.checked = several;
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
  let searched = $state<HTMLInputElement>();
  async function select(name: string) {
    selected = name;
    wanted = "";
    await tick();
    document.getElementById(`sheet-${name}`)?.scrollIntoView({ block: "nearest" });
    // A name can be typed at once.
    searched?.focus();
  }
  function move(step: number) {
    // A sheet that was solved may have left the filtered list.
    const order = shown.length > 0 ? shown : sheets;
    const position = order.findIndex(({ label }) => label === selected);
    const all = sheets.findIndex(({ label }) => label === selected);
    const isAfter = ({ label }: { label: string }) =>
      sheets.findIndex((sheet) => sheet.label === label) > all;
    const after = order.findIndex(isAfter);
    const from = after < 0 ? order.length : after;
    const target =
      position >= 0 ? order[position + step] : order[step > 0 ? from : from - 1];
    if (target) void select(target.label);
  }
  /** Chooses the first student that was found, then goes to the next sheet. */
  function onenter() {
    const first = found[0];
    if (!wanted.trim()) return move(1);
    if (!first || busy) return;
    wanted = "";
    void set({ identifier: first.identifier, unknown: false });
  }
  function onkeydown(event: KeyboardEvent) {
    const target = event.target as HTMLElement;
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return;
    if (target.closest("select, dialog")) return;
    if (event.key === "ArrowDown") move(1);
    else if (event.key === "ArrowUp") move(-1);
    else if (event.key === "Enter" && target === searched) onenter();
    else return;
    event.preventDefault();
  }
  function next() {
    const position = sheets.findIndex((sheet) => sheet.label === selected);
    const after = sheets.slice(position + 1).find((sheet) => toCheck(sheet.status));
    const sheet = after ?? remaining[0];
    if (sheet) void select(sheet.label);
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
  $effect(() => {
    void settings.finished;
    untrack(() => {
      void run(() => core.students(project)).then(() => {
        const first = remaining[0] ?? sheets[0];
        if (!selected && first) void select(first.label);
      });
    });
  });
</script>

<svelte:window {onkeydown} />

<div class="students">
  <section class="settings">
    {#if content}
      <div class="row" data-guide="students-list">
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
              onchange={(event) => changeSelect(event.currentTarget, "key")}
            >
              <option value="" disabled={!!content.key}>{t("to-choose")}</option>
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
              onchange={(event) => changeSelect(event.currentTarget, "code")}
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
              onchange={(event) => changeSeveral(event.currentTarget)}
            />
            {t("several-sheets")}
          </label>
          <button
            class="primary"
            data-guide="students-associate"
            disabled={busy || !content.key || !content.code}
            onclick={associate}
          >
            {t("associate")}
          </button>
        </div>
        {#if content.codes.length === 0}<p class="muted">{t("no-code")}</p>{/if}
      {/if}
    {/if}
    {#snippet conflict(choices: core.StudentChoices, reason: core.AssociationConflict)}
      <div class="conflict" role="alert">
        {#if reason.conflict === "other_key"}
          <p>{t("conflict-key", { count: reason.manual, column: reason.stored })}</p>
        {:else}
          <p>{t("conflict-students", { count: reason.moved.length })}</p>
          <ul class="problems">
            {#each reason.moved as { identifier, before, after } (identifier)}
              <li>
                {t("moved-student", {
                  identifier,
                  before: before ?? "?",
                  after: after ?? t("student-unlisted"),
                })}
              </li>
            {/each}
          </ul>
        {/if}
        <div class="row">
          <button onclick={() => (refused = null)}>{t("change-nothing")}</button>
          {#if reason.conflict === "other_students"}
            <button disabled={busy} onclick={() => store(choices, true)}>{t("keep-choices")}</button>
          {/if}
          <button disabled={busy} onclick={() => store(choices, false)}>{t("erase-choices")}</button>
        </div>
      </div>
    {/snippet}
    {#if refused}{@render conflict(refused.choices, refused.reason)}{/if}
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
        <label class="filter" data-guide="students-check">
          <input type="checkbox" bind:checked={onlyToCheck} />
          {t("only-to-check", { count: remaining.length })}
        </label>
        <ul>
          {#each shown as sheet (sheet.label)}
            <li id={`sheet-${sheet.label}`}>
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
            {#if remaining.length > 0}
              <button class="next" onclick={next}>{t("next-to-check")}</button>
            {/if}
          </div>
          <!-- Side by side, to compare them. -->
          <div class="identity" data-guide="students-choice">
            <div class="written">{#key selected}<NameImage {project} sheet={current} />{/key}</div>
            <p class={["chosen", { check: toCheck(current.status) }]} role="status">
              {#if chosen && current.status !== "unknown"}
                <strong>{current.name || chosen}</strong>
                {#if current.name}<span class="muted">{chosen}</span>{/if}
              {/if}
              <span>{t(`student-${current.status}`)}</span>
            </p>
          </div>
          <p class="muted">{t("students-keys")}</p>
          <div class="row">
            <input
              type="search"
              placeholder={t("search")}
              aria-label={t("search")}
              bind:this={searched}
              bind:value={wanted}
            />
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
                  class={{ first: index === 0 && wanted.trim() !== "" }}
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
  .conflict {
    display: grid;
    gap: 0.6rem;
    padding: 0.75rem 1rem;
    border-radius: 6px;
    color: var(--warning);
    background: var(--warning-surface);
  }
  .conflict p {
    margin: 0;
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
  .identity {
    display: flex;
    gap: 1.25rem;
    align-items: center;
  }
  .written {
    flex: 0 1 auto;
    min-width: 0;
  }
  .chosen {
    display: grid;
    flex: 1 0 14rem;
    gap: 0.2rem;
    max-width: 24rem;
    overflow-wrap: anywhere;
  }
  .chosen strong {
    font-size: 1.5rem;
    line-height: 1.2;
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
  /* The key Enter chooses it. */
  .names button.first {
    border-color: var(--accent);
  }
  .names button[aria-pressed="true"] {
    border-color: var(--accent);
    background: var(--selected);
  }
</style>
