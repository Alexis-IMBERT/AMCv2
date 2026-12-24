<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { t } from "./i18n.svelte";
  import { isRounded } from "./settings";
  import { isBusy, projectSettings } from "./work.svelte";

  let { project, changed }: { project: string; changed: () => void } = $props();

  /** Step of AMC, when the project had none. */
  const usual = "0.5";
  const work = untrack(() => projectSettings(project));
  const values = $derived(work.stored?.values ?? {});
  const rounded = $derived(isRounded(values));
  const disabled = $derived(isBusy(project));
  let step = "";

  async function save(name: "note_grain" | "note_arrondi", value: string) {
    if (name === "note_grain" && rounded) step = values["note_grain"] ?? "";
    work.set(name, value);
    await work.save();
    if (work.saved) changed();
  }
  onMount(() => work.load());
</script>

{#if work.stored}
  <div class="rounding">
    <label>
      <input
        type="checkbox"
        {disabled}
        checked={rounded}
        onchange={(event) =>
          save("note_grain", event.currentTarget.checked ? step || usual : "0")}
      />
      {t("round-marks")}
    </label>
    {#if rounded}
      <label>
        {t("round-step")}
        <input
          type="text"
          inputmode="decimal"
          {disabled}
          value={work.values["note_grain"]}
          aria-invalid={work.wrong === "note_grain"}
          onchange={(event) => save("note_grain", event.currentTarget.value)}
        />
      </label>
      <select
        {disabled}
        aria-label={t("set-note_arrondi")}
        value={work.values["note_arrondi"]}
        onchange={(event) => save("note_arrondi", event.currentTarget.value)}
      >
        <option value="inf">{t("set-note_arrondi-down")}</option>
        <option value="normal">{t("set-note_arrondi-nearest")}</option>
        <option value="sup">{t("set-note_arrondi-up")}</option>
      </select>
    {/if}
    {#if work.wrong}
      <span class="error" role="alert">{t("settings-wrong", { name: t(`set-${work.wrong}`) })}</span>
    {:else if work.error}
      <span class="error" role="alert">{work.error}</span>
    {/if}
  </div>
{/if}

<style>
  .rounding,
  label {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: center;
  }
  label {
    gap: 0.5rem;
  }
  input[type="text"] {
    width: 5rem;
    font: inherit;
    padding: 0.4rem 0.6rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    color: inherit;
    background: var(--surface);
  }
  [aria-invalid="true"] {
    border-color: var(--error);
  }
</style>
