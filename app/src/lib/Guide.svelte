<script lang="ts">
  import { untrack } from "svelte";
  import { guides, place, restart, textOf, turnOff, visit, type Screen } from "./guide";
  import { t } from "./i18n.svelte";

  let { screen }: { screen: Screen } = $props();

  /** Name of the bubble that is shown. */
  let shown = $state<string | null>(null);
  /** Those whose element is there: it depends on the project, which is read after
   * the screen is shown. */
  let names = $state.raw<string[]>([]);
  let bubble = $state<HTMLElement>();
  let position = $state.raw<{ left: number; top: number } | null>(null);
  let ring = $state.raw<DOMRect | null>(null);
  const index = $derived(shown === null ? -1 : names.indexOf(shown));

  const element = (name: string) =>
    document.querySelector<HTMLElement>(`[data-guide="${screen}-${name}"]`);
  const isThere = (name: string) => name === "start" || !!element(name)?.getClientRects().length;

  function go(name: string | undefined) {
    shown = name ?? null;
    position = null;
    if (name) element(name)?.scrollIntoView({ block: "nearest" });
  }
  function start() {
    names = [];
    go("start");
  }
  $effect(() => {
    void screen;
    untrack(() => (visit(screen) ? start() : go(undefined)));
  });
  $effect(() => {
    if (!shown || !bubble) return;
    const name = shown;
    const box = bubble;
    // The page may change under the bubble at any time.
    function follow() {
      names = guides[screen].filter((other) => other === name || isThere(other));
      const target = element(name)?.getBoundingClientRect() ?? null;
      const view = { width: window.innerWidth, height: window.innerHeight };
      const size = { width: box.offsetWidth, height: box.offsetHeight };
      ring = target;
      position = target
        ? place(target, size, view)
        : { left: (view.width - size.width) / 2, top: (view.height - size.height) / 2 };
    }
    follow();
    const timer = setInterval(follow, 200);
    window.addEventListener("scroll", follow, true);
    return () => {
      clearInterval(timer);
      window.removeEventListener("scroll", follow, true);
    };
  });
</script>

<svelte:window
  onkeydown={(event) => {
    if (event.key === "Escape" && !event.defaultPrevented) go(undefined);
  }}
/>

<button
  type="button"
  aria-pressed={shown !== null}
  onclick={() => {
    if (shown) return go(undefined);
    restart(screen);
    start();
  }}>{t("guide")}</button
>
{#if shown}
  {#if ring}
    <div
      class="ring"
      style:left={`${ring.left - 4}px`}
      style:top={`${ring.top - 4}px`}
      style:width={`${ring.width + 8}px`}
      style:height={`${ring.height + 8}px`}
    ></div>
  {/if}
  <div
    class="bubble"
    role="dialog"
    aria-label={t("guide")}
    bind:this={bubble}
    style:left={`${position?.left ?? 0}px`}
    style:top={`${position?.top ?? 0}px`}
    style:visibility={position ? "visible" : "hidden"}
  >
    <button
      type="button"
      class="close"
      aria-label={t("guide-skip")}
      title={t("guide-skip")}
      onclick={() => go(undefined)}>×</button
    >
    <p aria-live="polite">{t(textOf(screen, shown))}</p>
    <div class="row">
      <button type="button" class="link" onclick={() => { turnOff(); go(undefined); }}>
        {t("guide-off")}
      </button>
      <span class="muted">{index + 1}/{names.length}</span>
      {#if index > 0}
        <button type="button" onclick={() => go(names[index - 1])}>{t("guide-previous")}</button>
      {/if}
      {#if index < names.length - 1}
        <button type="button" class="primary" onclick={() => go(names[index + 1])}>{t("guide-next")}</button>
      {:else}
        <button type="button" class="primary" onclick={() => go(undefined)}>{t("guide-end")}</button>
      {/if}
    </div>
  </div>
{/if}

<style>
  .ring {
    position: fixed;
    z-index: 20;
    border: 3px solid var(--accent);
    border-radius: 10px;
    pointer-events: none;
  }
  .bubble {
    position: fixed;
    z-index: 21;
    display: grid;
    gap: 0.9rem;
    width: min(27rem, calc(100vw - 24px));
    padding: 1rem;
    border: 1px solid var(--accent);
    border-radius: 10px;
    color: var(--text);
    background: var(--surface);
    box-shadow: 0 8px 30px rgb(0 0 0 / 30%);
  }
  .close {
    position: absolute;
    top: 0.5rem;
    right: 0.5rem;
    padding: 0 0.5rem;
    border-color: transparent;
    font-size: 1.2rem;
  }
  p {
    padding-right: 1.5rem;
    white-space: pre-line;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
  }
  .link {
    margin-right: auto;
    padding-inline: 0;
    border: 0;
    color: var(--muted);
    background: none;
    text-decoration: underline;
  }
</style>
