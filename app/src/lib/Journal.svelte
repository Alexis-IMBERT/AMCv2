<script lang="ts">
  import { onMount } from "svelte";
  import * as core from "./core";
  import { t } from "./i18n.svelte";
  import { isJournalOn, isOnByDefault, journalFile, setJournal } from "./journal";

  let isOn = $state(isJournalOn());
  let file = $state("");
  let error = $state("");

  async function show() {
    error = "";
    try {
      await core.showResult(file);
    } catch (reason) {
      error = String(reason);
    }
  }
  onMount(async () => (file = await journalFile().catch(() => "")));
</script>

<div>
  <label>
    <input
      type="checkbox"
      checked={isOn}
      onchange={(event) => {
        isOn = event.currentTarget.checked;
        setJournal(isOn);
      }}
    />
    {t("journal")}
  </label>
  <p class="muted">{t("journal-hint")} {#if isOnByDefault()}{t("journal-default")}{/if}</p>
  {#if isOn && file}
    <p class="path">{file}</p>
    <button type="button" onclick={show}>{t("show-file")}</button>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

<style>
  div {
    display: grid;
    gap: 0.5rem;
    justify-items: start;
  }
  .path {
    overflow-wrap: anywhere;
  }
</style>
