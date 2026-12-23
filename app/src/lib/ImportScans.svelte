<script lang="ts">
  import { open as choose } from "@tauri-apps/plugin-dialog";
  import * as core from "./core";
  import { t } from "./i18n.svelte";

  let { project, imported }: { project: string; imported: () => Promise<void> } = $props();

  let files: string[] = [];
  let busy = $state(false);
  let asking = $state(false);
  let error = $state("");
  let result = $state<core.Imported | null>(null);

  async function chooseFiles() {
    const chosen = await choose({ multiple: true });
    if (!chosen) return;
    files = chosen;
    await read(null);
  }
  async function read(photocopied: boolean | null) {
    busy = true;
    asking = false;
    error = "";
    result = null;
    try {
      result = await core.importScans(project, files, photocopied);
    } catch (reason) {
      const { code, message } = core.failure(reason);
      if (code === "photocopies") asking = true;
      else error = message;
    }
    if (!asking) await imported();
    busy = false;
  }
</script>

<div class="import">
  <button class="primary" disabled={busy || asking} title={t("import-hint")} onclick={chooseFiles}>
    {busy ? t("importing") : t("import-scans")}
  </button>
  {#if asking}
    <div class="notice" role="alertdialog" aria-label={t("import-scans")}>
      <p>{t("photocopies-question")}</p>
      <button onclick={() => read(false)}>{t("photocopies-no")}</button>
      <button onclick={() => read(true)}>{t("photocopies-yes")}</button>
      <button onclick={() => (asking = false)}>{t("cancel")}</button>
    </div>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if result}
    <p role="status">
      {t("import-result", {
        read: result.read,
        replaced: result.replaced,
        unrecognized: result.unrecognized,
      })}
    </p>
    {#each result.problems as problem, index (index)}<p class="error">{problem}</p>{/each}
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
