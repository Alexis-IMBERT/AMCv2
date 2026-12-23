<script lang="ts">
  import Home from "./lib/Home.svelte";
  import Project from "./lib/Project.svelte";
  import { language, setLanguage } from "./lib/i18n.svelte";

  let project = $state<string | null>(null);
  setLanguage(language());
</script>

{#if project}
  {#key project}
    <Project {project} close={() => (project = null)} />
  {/key}
{:else}
  <Home open={(path) => (project = path)} />
{/if}
