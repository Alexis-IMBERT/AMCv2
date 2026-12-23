<script lang="ts">
  import { open as choose } from "@tauri-apps/plugin-dialog";
  import { untrack } from "svelte";
  import { t } from "./i18n.svelte";
  import { isBusy, scanImport } from "./work.svelte";

  let { project }: { project: string } = $props();

  const work = untrack(() => scanImport(project));

  async function chooseFiles() {
    const files = await choose({ multiple: true });
    if (files) await work.start(files);
  }
</script>

<div class="import">
  <button class="primary" disabled={isBusy(project) || work.asking} title={t("import-hint")} onclick={chooseFiles}>
    {work.busy ? t("importing") : t("import-scans")}
  </button>
  {#if work.asking}
    <div class="notice" role="alertdialog" aria-label={t("import-scans")}>
      <p>{t("photocopies-question")}</p>
      <button onclick={() => work.read(false)}>{t("photocopies-no")}</button>
      <button onclick={() => work.read(true)}>{t("photocopies-yes")}</button>
      <button onclick={() => (work.asking = false)}>{t("cancel")}</button>
    </div>
  {/if}
  {#if work.error}<p class="error" role="alert">{work.error}</p>{/if}
  {#if work.result}
    <p role="status">
      {t("import-result", {
        read: work.result.read,
        replaced: work.result.replaced,
        unrecognized: work.result.unrecognized,
      })}
    </p>
    {#if work.result.kept > 0}<p>{t("import-kept", { count: work.result.kept })}</p>{/if}
    {#each work.result.problems as problem, index (index)}<p class="error">{problem}</p>{/each}
  {/if}
</div>

<style>
  .import {
    display: grid;
    gap: 0.6rem;
    justify-items: start;
    max-height: 22rem;
    overflow: auto;
    overflow-wrap: anywhere;
  }
</style>
