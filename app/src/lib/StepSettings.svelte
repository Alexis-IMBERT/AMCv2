<script lang="ts">
  import { t } from "./i18n.svelte";
  import Settings from "./Settings.svelte";
  import type { GroupName } from "./settings";

  // Without a step, all the settings.
  let {
    project,
    step,
  }: { project: string; step?: { title: string; groups: GroupName[] } } = $props();
  let isOpen = $state(false);
  const title = $derived(step ? t("step-settings", { step: step.title }) : t("tab-settings"));
</script>

{#if step}
  <button type="button" class="wheel" aria-label={title} {title} onclick={() => (isOpen = true)}>
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="12" cy="12" r="3.2" />
      <circle cx="12" cy="12" r="6.8" />
      {#each [0, 45, 90, 135, 180, 225, 270, 315] as angle (angle)}
        <path d="M12 5.2V2.2" transform={`rotate(${angle} 12 12)`} />
      {/each}
    </svg>
  </button>
{:else}
  <button type="button" onclick={() => (isOpen = true)}>{title}</button>
{/if}
{#if isOpen}
  <Settings {project} {title} groups={step?.groups} close={() => (isOpen = false)} />
{/if}

<style>
  .wheel {
    display: grid;
    place-items: center;
    padding: 0.35rem;
  }
  svg {
    width: 1.3rem;
    height: 1.3rem;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.2;
  }
</style>
