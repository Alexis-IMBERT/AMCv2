<script lang="ts">
  // A text with bold letters, formulas and code. The window changes the text at
  // once; `change` receives its pieces a little later.
  import { onMount, untrack } from "svelte";
  import type { Piece } from "./core";
  import type { Sender, Tools } from "./editor.svelte";
  import { t } from "./i18n.svelte";
  import { chip, describe, end, read, render, same } from "./rich";

  let {
    pieces,
    label,
    version,
    numbers,
    lines = true,
    use,
    change,
    enter,
    leave,
  }: {
    pieces: Piece[];
    label: string;
    /** Grows when the text must be shown again, even while it is used. */
    version: number;
    /** Grows when the parts have other numbers. */
    numbers: number;
    /** Whether it can have several paragraphs. */
    lines?: boolean;
    /** Tells what the tools of the window act on. */
    use: (tools: Tools | null) => void;
    change: (pieces: Piece[], sender: Sender) => void;
    /** Instead of a new line. */
    enter?: () => void;
    /** The key backspace, in an empty text. */
    leave?: () => void;
  } = $props();

  let field: HTMLElement;
  let isUsed = $state(false);
  let isEmpty = $state(true);
  /** The source does not have this text: it stays here. */
  let isRefused = $state(false);
  /** The formula, or the code, that the user changes. */
  let open = $state.raw<HTMLElement | null>(null);
  let code = $state("");
  let codeField = $state<HTMLTextAreaElement>();
  const isMath = $derived(open?.dataset["kind"] === "math");

  let sent: Piece[] | null = [];
  let timer: ReturnType<typeof setTimeout> | undefined;
  let written = untrack(() => numbers);

  function show() {
    isRefused = false;
    clearTimeout(timer);
    timer = undefined;
    open = null;
    sent = pieces;
    render(field, pieces);
    isEmpty = pieces.length === 0;
  }
  let shown = -1;
  let place = -1;
  $effect(() => {
    const isForced = version !== shown;
    shown = version;
    // This field may now be that of another text.
    if (numbers !== place) untrack(() => (isRefused = false));
    place = numbers;
    const next = pieces;
    untrack(() => {
      if (isForced || (!isUsed && !timer && !isRefused && !same(next, read(field)))) show();
    });
  });

  function send() {
    clearTimeout(timer);
    timer = undefined;
    const now = read(field);
    if (sent && same(now, sent)) return;
    sent = now;
    change(now, {
      field: () => field,
      refuse: (isNow) => (isRefused = isNow),
      numbers: written,
      isAhead: () => {
        // This text is not kept: the next one is sent, even if it is the same.
        if (timer) sent = null;
        return sent !== now;
      },
    });
  }
  function changed() {
    written = numbers;
    end(field);
    isEmpty = field.textContent === "" && !field.querySelector("br:not([data-end])");
    clearTimeout(timer);
    timer = undefined;
    // Some code is only sent once it is written: it may cut the text.
    const isWritten = !open || isMath || document.activeElement !== codeField;
    if (isWritten) timer = setTimeout(send, 250);
  }
  onMount(() => () => {
    // The component goes away before the pause ends.
    if (timer) send();
    if (isUsed) use(null);
  });

  function range(): Range | null {
    const selection = getSelection();
    if (!selection || selection.rangeCount === 0) return null;
    const range = selection.getRangeAt(0);
    return field.contains(range.commonAncestorContainer) ? range : null;
  }
  function after(): number {
    const used = range();
    if (!open && !used) return 0;
    const place = document.createRange();
    if (used) place.setStart(used.endContainer, used.endOffset);
    else if (open) place.setStartAfter(open);
    place.setEnd(field, field.childNodes.length);
    return place.toString().length;
  }
  function insert(node: Node) {
    let place = range();
    if (!place) {
      place = document.createRange();
      place.selectNodeContents(field);
      place.collapse(false);
      const last = field.lastChild;
      if (last) place.setStartBefore(last);
      place.collapse(true);
    }
    place.deleteContents();
    place.insertNode(node);
    place.setStartAfter(node);
    place.collapse(true);
    const selection = getSelection();
    selection?.removeAllRanges();
    selection?.addRange(place);
    changed();
  }
  function style(name: "bold" | "italic") {
    field.focus();
    // Old, but every engine has it, and nothing replaces it.
    document.execCommand("styleWithCSS", false, "false");
    document.execCommand(name);
    changed();
  }
  function add(kind: "math" | "code") {
    const selected = range()?.toString() ?? "";
    const code = kind === "math" ? selected : `#${selected}`;
    const plain = { code, bold: false, italic: false };
    const element = chip(kind === "math" ? { kind, display: false, ...plain } : { kind, ...plain });
    insert(element);
    edit(element);
  }
  function edit(element: HTMLElement) {
    open = element;
    code = element.dataset["code"] ?? "";
  }
  $effect(() => codeField?.focus());
  function describeOpen(display = open?.dataset["display"] === "1") {
    if (!open) return;
    // The letters around it give its style.
    const plain = { code, bold: false, italic: false };
    describe(open, isMath ? { kind: "math", display, ...plain } : { kind: "code", ...plain });
    changed();
  }
  function closeCode() {
    const element = open;
    open = null;
    if (!element) return;
    const place = document.createRange();
    if (code.trim() === "" || code.trim() === "#") {
      place.setStartBefore(element);
      element.remove();
    } else {
      place.setStartAfter(element);
    }
    changed();
    field.focus();
    const selection = getSelection();
    selection?.removeAllRanges();
    selection?.addRange(place);
  }

  function pressed(event: KeyboardEvent) {
    if (event.isComposing) return;
    const isCommand = event.ctrlKey || event.metaKey;
    if (event.key === "Enter") {
      event.preventDefault();
      if (enter && !event.shiftKey) {
        send();
        enter();
      } else if (lines && !event.shiftKey) {
        insert(document.createTextNode("\n\n"));
      } else {
        insert(document.createElement("br"));
      }
    } else if (event.key === "Backspace" && isEmpty && leave) {
      event.preventDefault();
      leave();
    } else if (isCommand && !event.shiftKey && !event.altKey && /^[bim]$/i.test(event.key)) {
      event.preventDefault();
      const key = event.key.toLowerCase();
      if (key === "m") add("math");
      else style(key === "b" ? "bold" : "italic");
    }
  }
</script>

<div
  class="rich"
  role="group"
  aria-label={label}
  onfocusin={() => {
    isUsed = true;
    use({ style, add, after, send });
  }}
  onfocusout={(event) => {
    if (event.currentTarget.contains(event.relatedTarget as Node | null)) return;
    isUsed = false;
    send();
    use(null);
  }}
>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    class={["field", { empty: isEmpty, refused: isRefused }]}
    aria-invalid={isRefused}
    contenteditable="true"
    role="textbox"
    tabindex="0"
    aria-multiline={lines}
    aria-label={label}
    data-placeholder={label}
    bind:this={field}
    oninput={changed}
    onkeydown={pressed}
    onclick={(event) => {
      const element = (event.target as HTMLElement).closest<HTMLElement>(".chip");
      if (element) edit(element);
    }}
    onpaste={(event) => {
      event.preventDefault();
      const text = event.clipboardData?.getData("text/plain").replaceAll("\r", "") ?? "";
      if (text) insert(document.createTextNode(lines ? text : text.replace(/\s+/g, " ")));
    }}
    ondrop={(event) => event.preventDefault()}
  ></div>
  {#if open}
    <div class="code">
      <label>
        {t(isMath ? "edit-math" : "edit-code")}
        <textarea
          rows={Math.min(8, code.split("\n").length)}
          spellcheck="false"
          autocapitalize="off"
          bind:this={codeField}
          bind:value={code}
          oninput={() => describeOpen()}
          onkeydown={(event) => {
            if (event.key === "Escape" || (event.key === "Enter" && !event.shiftKey)) {
              event.preventDefault();
              event.stopPropagation();
              closeCode();
            }
          }}
        ></textarea>
      </label>
      {#if isMath}
        <label class="check">
          <input
            type="checkbox"
            checked={open.dataset["display"] === "1"}
            onchange={(event) => describeOpen(event.currentTarget.checked)}
          />
          {t("edit-math-display")}
        </label>
      {/if}
      <span class="muted">{t(isMath ? "edit-math-hint" : "edit-code-hint")}</span>
      <button onclick={closeCode}>{t("edit-done")}</button>
    </div>
  {/if}
</div>

<style>
  .rich {
    flex: 1;
    min-width: 0;
  }
  .field {
    min-height: 1.9rem;
    padding: 0.25rem 0.5rem;
    border: 1px solid transparent;
    border-radius: 6px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    cursor: text;
  }
  .field:hover {
    border-color: var(--border);
  }
  .field:focus {
    outline: none;
    border-color: var(--accent);
    background: var(--surface);
  }
  .field.refused {
    border-color: var(--error);
  }
  .empty::before {
    float: left;
    height: 0;
    color: var(--muted);
    content: attr(data-placeholder);
    pointer-events: none;
  }
  .field :global(.chip) {
    padding: 0.05rem 0.35rem;
    border-radius: 5px;
    font: 0.86em ui-monospace, monospace;
    background: var(--selected);
    cursor: pointer;
  }
  .field :global(.chip.math) {
    font-family: "Cambria Math", "STIX Two Math", serif;
    font-size: 1em;
    font-style: italic;
  }
  .field :global(.chip.comment) {
    padding: 0;
    font: italic 0.9em system-ui, sans-serif;
    color: var(--muted);
    background: none;
  }
  .code {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: center;
    margin: 0.3rem 0;
    padding: 0.6rem;
    border: 1px solid var(--accent);
    border-radius: 6px;
    background: var(--surface);
  }
  .code label:not(.check) {
    display: grid;
    flex: 1 1 100%;
    gap: 0.25rem;
  }
  .code .muted {
    flex: 1;
  }
  textarea {
    width: 100%;
    padding: 0.4rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    font: 0.95rem ui-monospace, monospace;
    color: inherit;
    background: var(--background);
    resize: vertical;
  }
</style>
