<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import Dialog from "./Dialog.svelte";
  import EditPart from "./EditPart.svelte";
  import EditPreview from "./EditPreview.svelte";
  import { Editor, option, type Tools } from "./editor.svelte";
  import type { QuestionKind } from "./core";
  import { t } from "./i18n.svelte";
  import { freeName } from "./rich";

  let { project, close }: { project: string; close: (isSaved: boolean) => void } = $props();

  const editor = untrack(() => new Editor(project));
  let isSource = $state(false);
  let isLeaving = $state(false);
  let hasSaved = false;
  let list = $state<HTMLElement>();
  const outline = $derived(editor.now?.outline);
  const parts = $derived(outline?.parts ?? []);
  const settings = $derived(outline?.settings);
  const problems = $derived(outline?.problems ?? []);
  // A source with mistakes in its syntax has no reliable parts.
  const showsSource = $derived(isSource || problems.length > 0);
  const numbers = $derived.by(() => {
    let number = 0;
    return parts.map((part) => (part.part === "question" ? ++number : 0));
  });
  const tools = $derived([
    { id: "edit-bold", name: t("edit-bold-letter"), action: (tools: Tools) => tools.style("bold") },
    { id: "edit-italic", name: t("edit-italic-letter"), action: (tools: Tools) => tools.style("italic") },
    { id: "edit-math", name: "√x", action: (tools: Tools) => tools.add("math") },
    { id: "edit-code", name: "#", action: (tools: Tools) => tools.add("code") },
  ]);
  const kinds: QuestionKind[] = ["choice", "open", "number"];

  onMount(() => {
    void editor.load();
    return () => editor.close();
  });

  $effect(() => {
    if (editor.arrivals > 0) untrack(() => void showSelected());
  });
  async function showSelected() {
    await tick();
    list?.querySelector(`[data-part="${editor.selected}"]`)?.scrollIntoView({ block: "nearest" });
  }
  $effect(() => {
    const next = editor.next;
    if (!next) return;
    untrack(() => {
      const used = document.activeElement;
      // The user may already be somewhere else.
      const isThere = list?.querySelector(`[data-part="${next.from}"]`)?.contains(used);
      const isNowhere = used === document.body && editor.selected === next.from;
      if (isThere || isNowhere) void focus(`[data-part="${next.part}"]`, next.after);
    });
  });
  async function focus(selector: string, after = 0) {
    await tick();
    const field = list?.querySelector<HTMLElement>(`${selector} .field`);
    field?.focus();
    field?.scrollIntoView({ block: "nearest" });
    if (!field) return;
    const end = document.createRange();
    end.selectNodeContents(field);
    if (field.lastChild) end.setStartBefore(field.lastChild);
    end.collapse(true);
    const texts: Text[] = [];
    const nodes = document.createTreeWalker(field, NodeFilter.SHOW_TEXT);
    while (nodes.nextNode()) texts.push(nodes.currentNode as Text);
    for (const text of after > 0 ? texts.reverse() : []) {
      end.setStart(text, Math.max(0, text.length - after));
      end.collapse(true);
      after -= text.length;
      if (after <= 0) break;
    }
    getSelection()?.removeAllRanges();
    getSelection()?.addRange(end);
  }
  async function add(kind: QuestionKind) {
    const names = parts.flatMap((part) => (part.part === "question" ? [part.name] : []));
    const near = parts[editor.selected ?? -1];
    const last = parts.findLast((part) => part.part === "question");
    const model = near?.part === "question" ? near : last;
    const added = await editor.change({
      change: "add_question",
      kind,
      name: freeName("question", names),
      group: model?.part === "question" ? model.group : null,
    });
    if (added) await focus(`[data-part="${editor.selected}"]`);
  }
  async function addText() {
    const part = parts[editor.selected ?? -1]?.movable ? editor.selected : null;
    const text = t("edit-new-text");
    if (!(await editor.change({ change: "add_text", part, text }))) return;
    await focus(`[data-part="${editor.selected}"]`);
    // It can be a paragraph of the text that was there: the first letter replaces it.
    const field = document.activeElement;
    if (!field) return;
    const nodes = document.createTreeWalker(field, NodeFilter.SHOW_TEXT);
    while (nodes.nextNode()) {
      const node = nodes.currentNode as Text;
      const start = node.data.lastIndexOf(text);
      if (start >= 0) getSelection()?.setBaseAndExtent(node, start, node, start + text.length);
    }
  }
  /** The field in use may have a text that the editor does not know. */
  function send() {
    editor.tools?.send();
    const field = document.activeElement;
    // Its place stays in the texts.
    if (field instanceof HTMLInputElement) field.blur();
  }
  async function save(force = false) {
    send();
    const isSaved = await editor.save(force);
    hasSaved ||= isSaved;
    return isSaved;
  }
  async function leave() {
    send();
    // After the last change.
    await tick();
    await editor.settled();
    if (editor.isChanged || editor.isRefused) isLeaving = true;
    else close(hasSaved);
  }
  function pressed(event: KeyboardEvent) {
    if (!(event.ctrlKey || event.metaKey) || event.altKey) return;
    const key = event.key.toLowerCase();
    if (["s", "y", "z"].includes(key)) send();
    if (key === "s") void save();
    else if (key === "z" && !event.shiftKey) void editor.undo();
    else if (key === "y" || key === "z") void editor.redo();
    else return;
    event.preventDefault();
  }
  async function showSource() {
    send();
    await editor.settled();
    if (!editor.showRefused()) isSource = true;
  }
  function selectPart(index: number) {
    editor.selected = index;
    isSource = false;
    void showSelected();
  }
  const setting = (name: string, value: string | number | null) =>
    editor.change({ change: "setting", name, value });
  const known = (name: string) => settings && !settings.others.includes(name);
</script>

<!-- Before the dialog, which keeps the keys for itself. -->
<svelte:window onkeydowncapture={pressed} />

<Dialog title={t("edit-title")} close={leave} full>
  <div class="editor">
    <div class="bar">
      <button class="primary" disabled={!editor.isChanged} onclick={() => save()}>{t("edit-save")}</button>
      <button disabled={editor.past.length === 0} onclick={() => editor.undo()}>{t("edit-undo")}</button>
      <button disabled={editor.future.length === 0} onclick={() => editor.redo()}>{t("edit-redo")}</button>
      <span class="muted" role="status">{editor.now ? t(editor.isChanged || editor.isRefused ? "edit-unsaved" : "edit-saved") : ""}</span>
      {#if !showsSource}
        <div class="tools" role="toolbar" aria-label={t("edit-tools")}>
          {#each tools as { name, id, action } (id)}
            <!-- The selection stays in the text. -->
            <button
              title={t(id)}
              aria-label={t(id)}
              disabled={!editor.tools}
              onmousedown={(event) => event.preventDefault()}
              onclick={() => editor.tools && action(editor.tools)}>{name}</button
            >
          {/each}
        </div>
      {/if}
      <div class="views">
        <button aria-pressed={!showsSource} disabled={problems.length > 0} onclick={() => (isSource = false)}>{t("edit-view-questions")}</button>
        <button aria-pressed={showsSource} onclick={showSource}>{t("edit-view-source")}</button>
      </div>
    </div>
    {#if isLeaving}
      <div class="notice" role="alertdialog" aria-label={t("edit-title")}>
        <span>{t("edit-leave")}</span>
        <button
          class="primary"
          onclick={async () => {
            isLeaving = false;
            // A text that was refused is not in the file.
            if ((await save()) && !editor.showRefused()) close(true);
          }}>{t("edit-save")}</button
        >
        <button
          onclick={() => {
            editor.forget();
            close(hasSaved);
          }}>{t("edit-discard")}</button
        >
        <button onclick={() => (isLeaving = false)}>{t("edit-stay")}</button>
      </div>
    {/if}
    {#if editor.conflict}
      <div class="notice" role="alert">
        <span>{t("edit-conflict")}</span>
        <button onclick={() => save(true)}>{t("edit-conflict-replace")}</button>
        <button onclick={() => editor.load()}>{t("edit-conflict-read")}</button>
      </div>
    {/if}
    {#if editor.forgotten !== null}
      <div class="notice" role="alert">
        <span>{t("edit-forgotten")}</span>
        <button onclick={() => editor.restore()}>{t("edit-restore")}</button>
        <button onclick={() => editor.forget()}>{t("edit-discard")}</button>
      </div>
    {/if}
    {#if editor.problem}<p class="error message" role="alert">{editor.problem}</p>{/if}
    <div class="columns">
      <div class="left" bind:this={list}>
        {#if !editor.now}
          {#if !editor.error}<p class="muted">{t("loading")}</p>{/if}
        {:else if showsSource}
          {#if problems[0]}
            <!-- The others often come from this one. -->
            <p class="error" role="alert">{t("edit-problem", { ...problems[0] })}</p>
          {/if}
          <textarea
            class="source"
            aria-label={t("edit-view-source")}
            spellcheck="false"
            autocapitalize="off"
            value={editor.now.source}
            oninput={(event) => {
              isSource = true;
              void editor.write(event.currentTarget.value);
            }}
          ></textarea>
        {:else}
          {#if settings}
            <details class="exam">
              <summary>{t("edit-settings")}</summary>
              <div>
                {#if known("lang")}
                  <label>
                    {t("edit-lang")}
                    <select value={option(settings, "lang") ?? "en"} onchange={(event) => setting("lang", event.currentTarget.value)}>
                      {#each [...new Set(["fr", "en", "de", "es", "it", "pt", "nl", String(option(settings, "lang") ?? "en")])] as lang (lang)}
                        <option value={lang}>{t(`edit-lang-${lang}`)}</option>
                      {/each}
                    </select>
                  </label>
                {/if}
                {#if known("columns")}
                  <label>
                    {t("edit-page-columns")}
                    <select value={String(option(settings, "columns") ?? 1)} onchange={(event) => setting("columns", event.currentTarget.value === "1" ? null : Number(event.currentTarget.value))}>
                      <option value="1">1</option>
                      <option value="2">2</option>
                    </select>
                  </label>
                {/if}
                {#if known("scoring")}
                  {#each ["single", "multiple"] as kind (kind)}
                    <label title={t("edit-scoring-hint")}>
                      {t(`edit-scoring-${kind}`)}
                      <input
                        placeholder={t("edit-scoring-default")}
                        value={option(settings, `scoring.${kind}`) ?? ""}
                        onchange={(event) => setting(`scoring.${kind}`, event.currentTarget.value.trim() || null)}
                      />
                    </label>
                  {/each}
                {/if}
              </div>
            </details>
          {/if}
          <ol>
            {#each parts as part, index (index)}
              <EditPart
                {editor}
                {part}
                {index}
                number={numbers[index] ?? 0}
                add={(answer) => focus(`[data-part="${index}"] ${answer < 0 ? "" : `[data-answer="${answer}"]`}`)}
              />
            {/each}
          </ol>
          <div class="add">
            {#each kinds as kind (kind)}
              <button onclick={() => add(kind)}>+ {t(`edit-add-${kind}`)}</button>
            {/each}
            <button onclick={addText}>+ {t("edit-text")}</button>
          </div>
        {/if}
      </div>
      <EditPreview {editor} select={selectPart} />
    </div>
  </div>
</Dialog>

<style>
  .editor {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
    padding: 0.5rem 1rem;
    border-bottom: 1px solid var(--border);
    background: var(--surface);
  }
  .tools {
    display: flex;
    margin-left: 0.5rem;
  }
  .tools button {
    min-width: 2.2rem;
    border-color: transparent;
  }
  .tools button:first-child {
    font-weight: 700;
  }
  .tools button:nth-child(2) {
    font-style: italic;
  }
  .views {
    display: flex;
    margin-left: auto;
  }
  .views button:first-child {
    border-radius: 6px 0 0 6px;
  }
  .views button:last-child {
    border-left: 0;
    border-radius: 0 6px 6px 0;
  }
  .views [aria-pressed="true"] {
    color: var(--accent);
    background: var(--selected);
  }
  .notice {
    border-radius: 0;
  }
  .message {
    padding: 0.5rem 1rem;
  }
  .columns {
    display: grid;
    flex: 1;
    grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr);
    min-height: 0;
  }
  .left {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
    min-height: 0;
    padding: 1rem;
    overflow: auto;
  }
  ol {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 0.6rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .add {
    position: sticky;
    bottom: -1rem;
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin: 0 -1rem -1rem;
    padding: 0.7rem 1rem;
    border-top: 1px solid var(--border);
    background: var(--background);
  }
  .source {
    flex: 1;
    min-height: 12rem;
    padding: 0.75rem;
    border: 1px solid var(--border);
    border-radius: 8px;
    font: 0.92rem/1.5 ui-monospace, monospace;
    color: inherit;
    background: var(--surface);
    resize: none;
  }
  summary {
    cursor: pointer;
  }
  .exam div {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem 1.2rem;
    padding: 0.7rem 0 0;
  }
  .exam label {
    display: flex;
    gap: 0.4rem;
    align-items: center;
  }
  .exam input {
    width: 9rem;
    padding: 0.3rem 0.5rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    font: inherit;
    color: inherit;
    background: var(--surface);
  }
</style>
