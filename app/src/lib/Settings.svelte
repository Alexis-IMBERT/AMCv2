<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import Dialog from "./Dialog.svelte";
  import { t } from "./i18n.svelte";
  import Journal from "./Journal.svelte";
  import {
    choiceText,
    groups as all,
    isForgotten,
    thresholdProblem,
    type Field,
    type GroupName,
  } from "./settings";
  import { isBusy, projectSettings } from "./work.svelte";

  let {
    project,
    title,
    groups,
    close,
  }: {
    project: string;
    title: string;
    groups?: GroupName[] | undefined;
    close: () => void;
  } = $props();

  // From a step, the others can still be shown.
  let isWhole = $state(untrack(() => !groups));
  let chosen = $state<GroupName>(untrack(() => groups?.[0]) ?? "reading");
  const shown = $derived(
    all.filter(({ name }) => (isWhole ? name === chosen : groups?.includes(name))),
  );
  const work = untrack(() => projectSettings(project));
  const problem = $derived(
    thresholdProblem(work.values, work.stored?.letters_in_boxes ?? false),
  );
  const isShown = ({ name }: Field) =>
    !name.startsWith("postcorrect") ||
    work.stored?.postcorrect ||
    work.stored?.values["postcorrect_student"] !== "0";
  /** The value of the project may be one that this window does not know. */
  function choices({ name, choices = [] }: Field): Field["choices"] {
    const value = work.stored?.values[name] ?? "";
    return choices.some(([known]) => known === value) ? choices : [...choices, [value]];
  }
  const label = (name: string) =>
    name.endsWith("_color") && name.startsWith("symbole")
      ? `${t(`set-${name.replace("_color", "_type")}`)} – ${t(`set-${name}`)}`
      : t(`set-${name}`);

  async function save(event: SubmitEvent) {
    event.preventDefault();
    await work.save();
    if (work.saved) return close();
    const wrong = all.find(({ fields }) => fields.some(({ name }) => name === work.wrong));
    if (!wrong) return;
    chosen = wrong.name;
    await tick();
    document.getElementById(`set-${work.wrong}`)?.focus();
  }
  function useHalf() {
    work.set("seuil", "0.5");
    work.set("seuil_up", "1");
  }
  onMount(() => work.load());
</script>

<Dialog title={isWhole ? t("tab-settings") : title} {close} locked={work.busy || work.changed.length > 0}>
<form onsubmit={save}>
  <div class={["body", { whole: isWhole }]}>
    {#if isWhole}
      <nav>
        {#each all as { name } (name)}
          <button
            type="button"
            aria-current={name === chosen ? "true" : undefined}
            onclick={() => (chosen = name)}>{t(`set-${name}`)}</button
          >
        {/each}
      </nav>
    {/if}
    <div class="fields">
      {#if work.stored}
        {#each shown as { name: group, fields } (group)}
          <h2>{t(`set-${group}`)}</h2>
          <fieldset disabled={isBusy(project)}>
            {#each fields.filter(isShown) as field (field.name)}
              {@render input(field)}
            {/each}
            {#if group === "reading" && problem}
              <div class="notice" role="status">
                <span>{t(`settings-${problem}`)}</span>
                {#if problem === "letters"}
                  <button type="button" onclick={useHalf}>{t("settings-letters-yes")}</button>
                {/if}
              </div>
            {/if}
          </fieldset>
        {/each}
      {/if}
      {#if !isWhole}
        <button type="button" class="all" onclick={() => (isWhole = true)}>{t("settings-all")}</button>
      {/if}
      {#if isWhole}
        <p class="muted">{t("settings-in-pages")}</p>
        <h2>{t("journal-title")}</h2>
        <Journal />
      {/if}
      <p class="muted">{t("settings-hint")}</p>
      {#if shown.some(({ fields }) => fields.some(({ name }) => isForgotten(name)))}
        <p class="muted">{t("settings-forgotten")}</p>
      {/if}
    </div>
  </div>
  <footer>
    <button class="primary" disabled={isBusy(project) || work.changed.length === 0}>
      {work.busy ? t("settings-saving") : t("settings-save")}
    </button>
    {#if work.changed.length > 0}
      <button type="button" disabled={work.busy} onclick={() => work.cancel()}>
        {t("settings-cancel")}
      </button>
    {/if}
    {#if work.wrong}
      <span class="error" role="alert">{t("settings-wrong", { name: label(work.wrong) })}</span>
    {:else if work.error}
      <span class="error" role="alert">{work.error}</span>
    {:else if work.changed.length > 0}
      <span class="muted">{t("settings-changed", { count: work.changed.length })}</span>
    {/if}
  </footer>
</form>
</Dialog>

{#snippet input(field: Field)}
  <div class="field">
    <label for={`set-${field.name}`}>{t(`set-${field.name}`)}{isForgotten(field.name) ? " *" : ""}</label>
    {#if field.kind === "flag"}
      <input
        id={`set-${field.name}`}
        type="checkbox"
        checked={work.values[field.name] === "1"}
        onchange={(event) => work.set(field.name, event.currentTarget.checked ? "1" : "0")}
      />
    {:else if field.kind === "choice"}
      <select
        id={`set-${field.name}`}
        value={work.values[field.name]}
        onchange={(event) => work.set(field.name, event.currentTarget.value)}
      >
        {#each choices(field) as [value, text] (value)}
          <option {value}>{text ? t(choiceText(field.name, text)) : value}</option>
        {/each}
      </select>
    {:else if field.kind === "long"}
      <textarea
        id={`set-${field.name}`}
        rows="3"
        value={work.values[field.name]}
        aria-invalid={work.wrong === field.name}
        aria-describedby={field.hint && `set-${field.name}-hint`}
        oninput={(event) => work.set(field.name, event.currentTarget.value)}
      ></textarea>
    {:else}
      <input
        id={`set-${field.name}`}
        type={field.kind === "color" ? "color" : "text"}
        inputmode={field.kind === "number" ? "decimal" : undefined}
        data-kind={field.kind}
        spellcheck="false"
        value={work.values[field.name]}
        aria-label={field.kind === "color" ? label(field.name) : undefined}
        aria-invalid={work.wrong === field.name}
        aria-describedby={field.hint && `set-${field.name}-hint`}
        oninput={(event) => work.set(field.name, event.currentTarget.value)}
      />
    {/if}
    {#if field.hint}
      <small class="muted" id={`set-${field.name}-hint`}>{t(`set-${field.name}-hint`)}</small>
    {/if}
  </div>
{/snippet}

<style>
  form {
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto;
    height: 100%;
  }
  .body {
    min-height: 0;
    overflow: auto;
  }
  .body.whole {
    display: grid;
    grid-template-columns: 14rem minmax(0, 1fr);
    overflow: hidden;
  }
  nav {
    display: grid;
    gap: 0.2rem;
    align-content: start;
    padding: 0.8rem;
    overflow: auto;
    border-right: 1px solid var(--border);
    background: var(--surface);
  }
  nav button {
    text-align: left;
    border-color: transparent;
  }
  nav button[aria-current] {
    color: var(--accent);
    background: var(--selected);
  }
  .fields {
    display: grid;
    gap: 0.9rem;
    align-content: start;
    padding: 1.2rem;
    overflow: auto;
  }
  .all {
    justify-self: start;
  }
  fieldset {
    display: grid;
    gap: 0.7rem;
    min-width: 0;
    margin: 0 0 0.6rem;
    padding: 0;
    border: 0;
  }
  .field {
    display: grid;
    grid-template-columns: 18rem minmax(0, 1fr);
    gap: 0.2rem 1rem;
    align-items: center;
    justify-items: start;
  }
  small {
    grid-column: 2;
  }
  input:not([type="checkbox"], [type="color"]),
  textarea {
    width: 100%;
    max-width: 28rem;
    font: inherit;
    padding: 0.4rem 0.6rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    color: inherit;
    background: var(--surface);
  }
  input[data-kind="number"] {
    width: 6rem;
  }
  [aria-invalid="true"] {
    border-color: var(--error);
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem 1rem;
    align-items: center;
    padding: 0.8rem 1.2rem;
    border-top: 1px solid var(--border);
    background: var(--surface);
  }
</style>
