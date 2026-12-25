<script lang="ts">
  import { onMount } from "svelte";
  import * as core from "./core";
  import { t } from "./i18n.svelte";

  let { project, sheet }: { project: string; sheet: core.Association } = $props();

  let image = $state("");
  let message = $state("");

  onMount(() => {
    let closed = false;
    core.nameImage(project, sheet).then(
      (file) => {
        if (closed) return;
        if (file.byteLength === 0) message = t("no-name-image");
        else image = URL.createObjectURL(new Blob([file], { type: "image/jpeg" }));
      },
      (reason) => (message = t("image-error", { error: String(reason) })),
    );
    return () => {
      closed = true;
      URL.revokeObjectURL(image);
    };
  });
</script>

{#if image}
  <img src={image} alt={t("name-image")} />
{:else if message}
  <p class="muted">{message}</p>
{/if}

<style>
  img {
    display: block;
    align-self: start;
    max-width: 100%;
    max-height: 40vh;
    border: 1px solid var(--border);
    border-radius: 6px;
  }
</style>
