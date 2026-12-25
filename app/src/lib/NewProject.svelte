<script lang="ts">
  import { open as choose } from "@tauri-apps/plugin-dialog";
  import * as core from "./core";
  import { language, languages, t } from "./i18n.svelte";

  let { created, cancel }: { created: (path: string) => void; cancel: () => void } = $props();

  let models = $state<core.Model[]>([]);
  let name = $state("");
  let folder = $state<string | null>(null);
  let kind = $state<"example" | "file">("example");
  let model = $state("");
  let file = $state<string | null>(null);
  let working = $state(false);
  let error = $state("");

  const description = $derived(models.find((other) => other.id === model)?.description);
  const ready = $derived(name.trim() && folder && (kind === "example" ? model : file));
  const separator = $derived(folder?.includes("\\") ? "\\" : "/");

  async function load() {
    try {
      const all = await core.models();
      // Those of the language of the window come first.
      const rank = (other: core.Model) => (other.language === language() ? 0 : 1);
      models = all.toSorted((a, b) => rank(a) - rank(b));
      model = models[0]?.id ?? "";
      folder ??= await core.projectsFolder();
    } catch (reason) {
      error = String(reason);
    }
  }
  void load();

  async function chooseFolder() {
    folder = (await choose({ directory: true, defaultPath: folder ?? undefined })) ?? folder;
  }
  async function chooseFile() {
    const filters = [
      { name: "LaTeX, Typst, AMC-TXT, ZIP", extensions: ["tex", "typ", "txt", "zip"] },
    ];
    file = (await choose({ multiple: false, filters })) ?? file;
  }
  async function create(event: SubmitEvent) {
    event.preventDefault();
    if (!ready || !folder || working) return;
    working = true;
    error = "";
    try {
      const origin = kind === "example" ? { model, file: null } : { model: null, file };
      created(await core.createProject(folder, name, origin));
    } catch (reason) {
      const { code, message } = core.failure(reason);
      const known = core.creationErrors.find((other) => other === code);
      error = known ? t(`error-${known}`, { error: message }) : message;
    }
    working = false;
  }
</script>

<form onsubmit={create}>
  <h2>{t("new-project")}</h2>
  <label>
    {t("project-name")}
    <input type="text" bind:value={name} />
  </label>
  <div class="row">
    <span>{t("project-folder")}</span>
    {#if folder}<span class="path">{folder}</span>{/if}
    <button type="button" onclick={chooseFolder}>{t("choose-folder")}</button>
  </div>
  <fieldset>
    <legend>{t("source-from")}</legend>
    <label><input type="radio" bind:group={kind} value="example" /> {t("from-example")}</label>
    <label><input type="radio" bind:group={kind} value="file" /> {t("from-file")}</label>
    {#if kind === "example"}
      <select aria-label={t("example")} bind:value={model}>
        {#each Object.entries(languages) as [code, label] (code)}
          <optgroup {label}>
            {#each models.filter((other) => other.language === code) as { id, title } (id)}
              <option value={id}>{title}</option>
            {/each}
          </optgroup>
        {/each}
      </select>
      <p class="muted">{description}</p>
    {:else}
      <div class="row">
        {#if file}<span class="path">{file}</span>{/if}
        <button type="button" onclick={chooseFile}>{t("choose-source")}</button>
      </div>
      <p class="muted">{t("source-hint")}</p>
    {/if}
  </fieldset>
  {#if folder && name.trim()}
    <p class="muted path">{t("created-in", { path: folder + separator + name.trim() })}</p>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="row">
    <button class="primary" disabled={!ready || working}>{t("create-project")}</button>
    <button type="button" onclick={cancel}>{t("cancel")}</button>
  </div>
</form>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
  }
  form,
  fieldset {
    display: grid;
    gap: 0.75rem;
    justify-items: start;
    width: 100%;
    min-width: 0;
  }
  .path {
    overflow-wrap: anywhere;
  }
  fieldset {
    margin: 0;
    padding: 0.75rem 1rem;
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  input[type="text"] {
    width: 20rem;
    max-width: 100%;
    font: inherit;
    padding: 0.4rem 0.6rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--surface);
  }
  select {
    max-width: 100%;
  }
</style>
