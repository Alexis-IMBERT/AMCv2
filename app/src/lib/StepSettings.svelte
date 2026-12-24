<script lang="ts">
  import { t } from "./i18n.svelte";
  import Settings from "./Settings.svelte";
  import type { GroupName } from "./settings";

  // Without groups, all of them.
  let { project, groups }: { project: string; groups?: GroupName[] } = $props();
  let isOpen = $state(false);
</script>

<button type="button" onclick={() => (isOpen = true)}>
  {t(groups ? "step-settings" : "tab-settings")}
</button>
{#if isOpen}<Settings {project} {groups} close={() => (isOpen = false)} />{/if}
