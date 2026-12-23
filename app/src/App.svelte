<script lang="ts">
  import Home from "./lib/Home.svelte";
  import Project from "./lib/Project.svelte";
  import { language, setLanguage } from "./lib/i18n.svelte";

  // A subject that was kept is opened from its project, which comes back after.
  let projects = $state<string[]>([]);
  const project = $derived(projects.at(-1));
  setLanguage(language());
</script>

{#if project}
  {#key project}
    <Project {project} close={() => projects.pop()} openProject={(path) => projects.push(path)} />
  {/key}
{:else}
  <Home open={(path) => projects.push(path)} />
{/if}
