<script lang="ts">
  // The pages of the first sheet, as they are now.
  import type { Editor } from "./editor.svelte";
  import { t } from "./i18n.svelte";

  let { editor, select }: { editor: Editor; select: (part: number) => void } = $props();

  let images = $state.raw<string[]>([]);
  let frame: HTMLElement;
  const mistakes = $derived(editor.preview?.mistakes ?? []);
  /** Those of the syntax are beside the source. */
  const shown = $derived(editor.now?.outline.problems.length ? [] : mistakes.slice(0, 5));
  const parts = $derived(editor.now?.outline.parts ?? []);
  const spots = $derived(editor.pages?.spots ?? []);
  const partOf = (question: string) =>
    parts.findIndex((part) => part.part === "question" && part.name === question);

  $effect(() => {
    const urls = (editor.pages?.pages ?? []).map((page) =>
      URL.createObjectURL(new Blob([page], { type: "image/svg+xml" })),
    );
    images = urls;
    return () => urls.forEach((url) => URL.revokeObjectURL(url));
  });

  const selected = $derived(editor.selected === null ? undefined : parts[editor.selected]);
  const name = $derived(selected?.part === "question" ? selected.name : null);
  const spot = $derived(spots.find((spot) => spot.question === name));
  const place = $derived(spot ? `${spot.page} ${spot.top}` : "");
  $effect(() => {
    if (!place || !spot) return;
    const page = frame.querySelectorAll<HTMLElement>(".page")[spot.page];
    if (!page) return;
    const top = page.offsetTop + spot.top * page.offsetHeight;
    const isSeen = top > frame.scrollTop && top < frame.scrollTop + frame.clientHeight - 80;
    if (!isSeen) frame.scrollTo({ top: top - 60, behavior: "smooth" });
  });
  function pointed(event: MouseEvent, page: number) {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    const top = (event.clientY - box.top) / box.height;
    const above = spots.filter((spot) => spot.page < page || (spot.page === page && spot.top <= top + 0.01));
    const last = above.at(-1);
    const part = last ? partOf(last.question) : -1;
    if (part >= 0) select(part);
  }
  /** The part of a mistake, from its line. */
  function partAt(place: [string, number] | null) {
    if (!place) return -1;
    return parts.findIndex((part) => part.first_line <= place[1] && place[1] <= part.last_line);
  }
</script>

<section aria-label={t("edit-preview")}>
  <div class="row">
    <span class="muted">{t("edit-preview-hint")}</span>
    <label>
      <input type="checkbox" checked={editor.answers} onchange={(event) => editor.showAnswers(event.currentTarget.checked)} />
      {t("edit-preview-answers")}
    </label>
  </div>
  {#if mistakes.length > 0}
    <div class="mistakes" role="alert">
      <p>{t("edit-mistakes")}</p>
      <ul>
        {#each shown as { place, message }, index (index)}
          <li>
            {#if partAt(place) >= 0}
              <button onclick={() => select(partAt(place))}>{t("edit-show")}</button>
            {/if}
            {place ? t("edit-problem", { line: place[1], message }) : message}
          </li>
        {/each}
      </ul>
    </div>
  {/if}
  <div class={["pages", { old: mistakes.length > 0 }]} bind:this={frame}>
    {#each images as image, page (page)}
      <!-- The parts of the left column are there for the keyboard. -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="page" onclick={(event) => pointed(event, page)}>
        <img src={image} alt={t("edit-page", { number: page + 1 })} />
        {#if spot?.page === page}<span class="spot" style:top={`${spot.top * 100}%`}></span>{/if}
      </div>
    {:else}
      {#if mistakes.length === 0}<p class="muted">{t("loading")}</p>{/if}
    {/each}
  </div>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-left: 1px solid var(--border);
    background: var(--surface);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 1rem;
    align-items: center;
    justify-content: space-between;
    padding: 0.5rem 1rem;
  }
  label {
    display: flex;
    gap: 0.4rem;
    align-items: center;
  }
  .mistakes {
    max-height: 40%;
    padding: 0.6rem 1rem;
    overflow: auto;
    color: var(--error);
  }
  .mistakes ul {
    margin: 0.3rem 0 0;
    padding: 0;
    list-style: none;
  }
  .mistakes button {
    padding: 0.1rem 0.5rem;
  }
  .pages {
    position: relative;
    display: grid;
    flex: 1;
    gap: 1rem;
    align-content: start;
    min-height: 0;
    padding: 0.5rem 1rem 1rem;
    overflow: auto;
  }
  .old {
    opacity: 0.5;
  }
  .page {
    position: relative;
    cursor: pointer;
  }
  img {
    display: block;
    width: 100%;
    border: 1px solid var(--border);
    background: #fff;
  }
  .spot {
    position: absolute;
    left: 0;
    width: 4px;
    height: 2.2rem;
    border-radius: 2px;
    background: #1f5fbf;
  }
</style>
