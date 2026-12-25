<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { enqueue, settled } from "./changes";
  import * as core from "./core";
  import { number, t } from "./i18n.svelte";
  import { enlarged, sheetName, type Entry } from "./pages";
  import { isBusy } from "./work.svelte";

  let {
    project,
    page,
    changed,
    previous,
    next,
    verified,
  }: {
    project: string;
    page: Entry;
    changed: () => Promise<void>;
    previous: (() => void) | undefined;
    next: (() => void) | undefined;
    /** Goes on after the page was verified. */
    verified: () => void;
  } = $props();

  let content = $state.raw<core.PageBoxes | null>(null);
  let image = $state("");
  let size = $state.raw({ width: 0, height: 0 });
  let error = $state("");
  let imageError = $state("");
  // Changes may still be stored after another page is chosen: they must not go
  // to that one.
  const target = untrack(() => ({ project, page }));
  /** Changes to store. */
  let waiting = $state(0);
  // The page may be about to be replaced.
  const blocked = $derived(isBusy(target.project));

  // The positions are in pixels of the scan, or in the unit of the subject.
  const area = $derived(content?.scan && size.width > 0 ? size : content);

  async function load() {
    try {
      content = await core.pageBoxes(target.project, target.page);
    } catch (reason) {
      error = String(reason);
    }
  }
  function change(action: () => Promise<void>) {
    waiting += 1;
    void enqueue(async () => {
      error = "";
      try {
        await action();
        await changed();
      } catch (reason) {
        error = String(reason);
      }
      await load();
      waiting -= 1;
    });
  }
  function toggle({ question, answer }: core.ReadBox) {
    if (blocked) return;
    change(async () => {
      // The changes before this one are now stored.
      const same = (box: core.ReadBox) => box.question === question && box.answer === answer;
      const box = content?.boxes.find(same);
      if (box) await core.setBox(target.project, target.page, box, !box.ticked);
    });
  }
  function verify(value: boolean) {
    if (blocked || waiting > 0 || page.status === "missing") return;
    change(async () => {
      await core.setVerified(target.project, target.page, value);
      // Not before: an error must be seen on its page.
      if (value && !closed) verified();
    });
  }
  let section: HTMLElement;
  const scroll = (direction: number) =>
    section.scrollBy({ top: direction * section.clientHeight * 0.85 });
  function onkeydown(event: KeyboardEvent) {
    const target = event.target as HTMLElement;
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return;
    if (target.closest("input, textarea, select, dialog")) return;
    if (event.key === "ArrowDown" || event.key === "ArrowRight") next?.();
    else if (event.key === "ArrowUp" || event.key === "ArrowLeft") previous?.();
    else if (event.key === "PageDown") scroll(1);
    else if (event.key === "PageUp") scroll(-1);
    // Not when the key is kept down: several pages would be verified.
    else if (event.key.toLowerCase() === "v" && !event.repeat) verify(true);
    else return;
    event.preventDefault();
  }
  const label = (box: core.ReadBox) =>
    t("box-label", { question: box.name ?? String(box.question), answer: box.answer });
  const details = (box: core.ReadBox) =>
    [
      label(box),
      box.darkness !== null && t("box-darkness", { value: number(box.darkness) }),
      box.by_hand !== null && t("box-by-hand"),
    ]
      .filter(Boolean)
      .join("\n");
  /** The outline is around the box, to show what is in it. */
  const outline = (box: core.ReadBox) => enlarged(box.corners, 1.35);
  /** Half of the side of a box. */
  const radius = ([a, b]: core.ReadBox["corners"]) => Math.hypot(b[0] - a[0], b[1] - a[1]) / 2;

  let closed = false;
  onMount(() => {
    void settled().then(load);
    core.pageImage(target.project, target.page).then(
      (file) => {
        if (!closed) image = URL.createObjectURL(new Blob([file], { type: "image/jpeg" }));
      },
      (reason: unknown) => (imageError = String(reason)),
    );
    return () => {
      closed = true;
      URL.revokeObjectURL(image);
    };
  });
</script>

<svelte:window {onkeydown} />

<section bind:this={section}>
  <header>
    <button disabled={!previous} onclick={previous} title={`${t("previous")} (←)`}>‹</button>
    <button disabled={!next} onclick={next} title={`${t("next")} (→)`}>›</button>
    <h2>{t("sheet", { sheet: sheetName(page) })}, {t("page", { page: page.page })}</h2>
    {#if page.verified}<span class="verified" role="status">✓ {t("state-verified")}</span>{/if}
    <button
      data-guide="pages-verify"
      class={["verify", { primary: !page.verified }]}
      disabled={waiting > 0 || blocked || page.status === "missing"}
      title="V"
      onclick={() => verify(!page.verified)}
    >
      {t(page.verified ? "unverify" : "verify")}
    </button>
    <button
      disabled={waiting > 0 || blocked || page.status !== "corrected"}
      onclick={() => change(() => core.undoTicked(target.project, target.page))}
    >
      {content && !content.scan ? t("undo-missing") : t("undo")}
    </button>
  </header>
  <p class="muted">{t(blocked ? "busy" : "correct-hint")}</p>
  <p class="muted">{t("pages-keys")}</p>
  {#if content && !content.scan}<p class="notice">{t("not-scanned")}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if imageError}<p class="error" role="alert">{t("image-error", { error: imageError })}</p>{/if}
  {#if area && content}
    <div class="sheet" data-guide="pages-page" style:aspect-ratio={`${area.width} / ${area.height}`}>
      {#if image}
        <img
          src={image}
          alt=""
          onload={({ currentTarget: loaded }) =>
            (size = {
              width: (loaded as HTMLImageElement).naturalWidth,
              height: (loaded as HTMLImageElement).naturalHeight,
            })}
        />
      {/if}
      {#if !content.scan || size.width > 0}
        <svg viewBox={`0 0 ${area.width} ${area.height}`}>
          {#each content.boxes as box (`${box.question}.${box.answer}`)}
            <polygon
              points={outline(box).map((corner) => corner.join(",")).join(" ")}
              class={{ ticked: box.ticked }}
              role="checkbox"
              aria-checked={box.ticked}
              aria-disabled={blocked}
              aria-label={label(box)}
              tabindex="0"
              onclick={() => toggle(box)}
              onkeydown={(event) => {
                if (event.key !== " " && event.key !== "Enter") return;
                event.preventDefault();
                toggle(box);
              }}
            >
              <title>{details(box)}</title>
            </polygon>
            {#if box.by_hand !== null}
              <circle
                cx={outline(box)[1]?.[0]}
                cy={outline(box)[1]?.[1]}
                r={radius(box.corners) * 0.4}
              />
            {/if}
          {/each}
        </svg>
      {/if}
    </div>
  {:else if !error}
    <p class="muted">{t("loading")}</p>
  {/if}
</section>

<style>
  section {
    display: grid;
    gap: 0.75rem;
    align-content: start;
    padding: 0.75rem 1rem 2rem;
    overflow: auto;
  }
  header {
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }
  .verified {
    font-weight: 600;
    color: var(--accent);
  }
  .verify {
    margin-left: auto;
  }
  .sheet {
    position: relative;
    width: 100%;
    max-width: 62rem;
    margin: 0 auto;
    background: #fff;
    box-shadow: 0 0 0 1px var(--border);
  }
  img,
  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  /* Nothing is drawn over the box itself. */
  polygon {
    fill: transparent;
    stroke: #1f5fbf;
    stroke-width: 1.5;
    vector-effect: non-scaling-stroke;
    pointer-events: all;
    cursor: pointer;
    outline: none;
  }
  polygon.ticked {
    stroke: #d63031;
    stroke-width: 3.5;
  }
  polygon:hover {
    stroke-width: 5;
  }
  polygon:focus-visible {
    stroke-width: 6;
  }
  /* A box that was changed by hand. */
  circle {
    fill: #1f5fbf;
    pointer-events: none;
  }
</style>
