<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { t } from "./i18n.svelte";
  import { choiceText, groups, isForgotten, thresholdProblem, type Field } from "./settings";
  import { isBusy, projectSettings } from "./work.svelte";

  let { project }: { project: string } = $props();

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
    if (!work.wrong) return;
    const field = document.getElementById(`set-${work.wrong}`);
    field?.closest("details")?.setAttribute("open", "");
    field?.focus();
  }
  function useHalf() {
    work.set("seuil", "0.5");
    work.set("seuil_up", "1");
  }
  onMount(() => work.load());
</script>

<form onsubmit={save}>
  <p class="muted">{t("settings-hint")}</p>
  <p class="muted">{t("settings-forgotten")}</p>
  {#if work.stored}
    {#each groups as { name: group, fields }, index (group)}
      <details open={index < 2}>
        <summary><h2>{t(`set-${group}`)}</h2></summary>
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
      </details>
    {/each}
  {/if}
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
    {:else if work.saved}
      <span role="status">{t("settings-saved")}</span>
    {/if}
  </footer>
</form>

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
    gap: 1rem;
    max-width: 60rem;
    padding: 1.5rem 1.5rem 0;
  }
  summary {
    cursor: pointer;
  }
  summary h2 {
    display: inline;
  }
  fieldset {
    display: grid;
    gap: 0.7rem;
    min-width: 0;
    margin: 0.8rem 0 0.5rem;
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
    position: sticky;
    bottom: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem 1rem;
    align-items: center;
    padding: 0.8rem 0;
    border-top: 1px solid var(--border);
    background: var(--background);
  }
</style>
