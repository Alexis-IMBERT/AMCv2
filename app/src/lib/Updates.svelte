<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "./i18n.svelte";
  import { EXPLAINED, updates } from "./versions.svelte";
  import { isWorking } from "./work.svelte";

  const version = $derived(updates.found?.version ?? "");
  const explained = $derived(EXPLAINED.get(updates.error));
  const percent = $derived(Math.round(updates.progress * 100));
  onMount(() => void updates.start());
</script>

<div>
  <label>
    <input
      type="checkbox"
      checked={updates.automatic}
      onchange={(event) => updates.setAutomatic(event.currentTarget.checked)}
    />
    {t("updates-automatic")}
  </label>
  <p class="muted">{t("updates-hint")}</p>
  <div role="status">
    {#if updates.step === "looking"}
      <p>{t("updates-looking")}</p>
    {:else if updates.step === "none"}
      <p>{t("updates-none")}</p>
    {:else if updates.step === "found"}
      <p><strong>{t("updates-found", { version })}</strong></p>
      {#if updates.found?.must_move}<p>{t("updates-move")}</p>{/if}
    {:else if updates.step === "ready" || updates.step === "installing"}
      <p><strong>{t("updates-ready", { version })}</strong></p>
      {#if isWorking()}<p>{t("updates-working")}</p>{/if}
    {/if}
  </div>
  {#if updates.step === "downloading"}
    <label>
      <progress max="1" value={updates.progress}></progress>
      {t("updates-downloading", { percent })}
    </label>
  {/if}
  <div class="row">
    {#if updates.step === "found" && updates.found?.can_install}
      <button type="button" class="primary" onclick={() => updates.download()}>
        {t("updates-download")}
      </button>
    {/if}
    {#if updates.step === "ready" || updates.step === "installing"}
      <button
        type="button"
        class="primary"
        disabled={isWorking() || updates.step === "installing"}
        onclick={() => updates.install()}>{t("updates-install")}</button
      >
    {/if}
    {#if updates.found}
      <button type="button" onclick={() => updates.open()}>{t("updates-page")}</button>
    {:else}
      <button type="button" disabled={updates.step === "looking"} onclick={() => updates.look()}>
        {t("updates-look")}
      </button>
    {/if}
  </div>
  {#if updates.error}
    <p class="error" role="alert">{explained ? t(explained) : t("updates-error", { error: updates.error })}</p>
  {/if}
</div>

<style>
  div {
    display: grid;
    gap: 0.5rem;
    justify-items: start;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
  }
</style>
