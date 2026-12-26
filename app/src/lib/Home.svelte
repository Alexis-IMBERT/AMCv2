<script lang="ts">
  import { open as choose } from "@tauri-apps/plugin-dialog";
  import Feedback from "./Feedback.svelte";
  import Guide from "./Guide.svelte";
  import Journal from "./Journal.svelte";
  import NewProject from "./NewProject.svelte";
  import Updates from "./Updates.svelte";
  import { language, languages, setLanguage, t, type Language } from "./i18n.svelte";
  import { forget, recent } from "./recent";
  import { updates } from "./versions.svelte";

  let { open }: { open: (path: string) => void } = $props();
  let paths = $state(recent());
  let creating = $state(false);

  async function chooseFolder() {
    const path = await choose({ directory: true });
    if (path) open(path);
  }
  const name = (path: string) => path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
</script>

{#snippet newVersions()}
  <section>
    <h2>{t("updates")}</h2>
    <Updates />
  </section>
{/snippet}

<main>
  <header>
    <h1>AMCv2</h1>
    <label>
      {t("language")}
      <select
        value={language()}
        onchange={(event) => setLanguage(event.currentTarget.value as Language)}
      >
        {#each Object.entries(languages) as [code, label] (code)}
          <option value={code}>{label}</option>
        {/each}
      </select>
    </label>
  </header>
  {#if !creating && updates.isNews}{@render newVersions()}{/if}
  {#if creating}
    <NewProject created={open} cancel={() => (creating = false)} />
  {:else}
    <div class="row">
      <button class="primary" data-guide="home-open" onclick={chooseFolder}>{t("open-project")}</button>
      <button data-guide="home-new" onclick={() => (creating = true)}>{t("new-project")}</button>
    </div>
    <p class="muted">{t("open-hint")}</p>
  {/if}
  {#if !creating && paths.length > 0}
    <h2>{t("recent-projects")}</h2>
    <ul>
      {#each paths as path (path)}
        <li>
          <button class="project" onclick={() => open(path)}>
            <strong>{name(path)}</strong>
            <span class="muted">{path}</span>
          </button>
          <button
            aria-label={`${t("forget")} : ${name(path)}`}
            title={t("forget")}
            onclick={() => (paths = forget(path))}>×</button
          >
        </li>
      {/each}
    </ul>
  {/if}
  {#if !creating}
    <Guide screen="home" />
    <section data-guide="home-help">
      <h2>{t("help-title")}</h2>
      <p>{t("help-text")}</p>
      <Feedback />
      <Journal />
    </section>
    {#if !updates.isNews}{@render newVersions()}{/if}
  {/if}
</main>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
  }
  main {
    display: grid;
    gap: 1rem;
    justify-items: start;
    max-width: 42rem;
    margin: 0 auto;
    padding: 3rem 1.5rem;
  }
  section {
    display: grid;
    gap: 0.75rem;
    justify-items: start;
    margin-top: 1rem;
    padding-top: 1rem;
    border-top: 1px solid var(--border);
  }
  section h2 {
    margin-top: 0;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    width: 100%;
  }
  h2 {
    margin-top: 1rem;
  }
  ul {
    display: grid;
    gap: 0.5rem;
    width: 100%;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    gap: 0.5rem;
  }
  .project {
    display: grid;
    flex: 1;
    min-width: 0;
    text-align: left;
  }
  .project span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
