<script lang="ts">
  // A part of the source in the visual editor.
  import type { Change, OptionValue, Part, Piece } from "./core";
  import { option, type Editor } from "./editor.svelte";
  import { t } from "./i18n.svelte";
  import Rich from "./Rich.svelte";
  import { freeName } from "./rich";

  let {
    editor,
    part,
    index,
    number,
    add,
  }: {
    editor: Editor;
    part: Part;
    index: number;
    /** Of the question, in the order of the source. */
    number: number;
    /** Asks for the focus of an answer, once it is there. */
    add: (answer: number) => void;
  } = $props();

  const isSelected = $derived(editor.selected === index);
  const parts = $derived(editor.now?.outline.parts ?? []);
  const isMovable = (to: number) => part.movable && (parts[to]?.movable ?? false);
  /** Changes with the same name are undone together. */
  const make = (change: Change, name = "") => editor.change(change, name && `${name} ${index}`);
  const options = $derived(part.part === "text" ? null : part.options);
  const value = (name: string) => (options ? option(options, name) : undefined);
  /** Written with code: this window must not replace it. */
  const isCode = (name: string) => options?.others.includes(name) ?? false;
  const set = (name: string, value: OptionValue | null, together = "") =>
    make({ change: "option", part: index, name, value }, together);

  const isMultiple = $derived(value("multiple") === true);
  async function choose(answer: number, good: boolean) {
    if (part.part !== "question") return;
    if (!isMultiple && good) {
      // A single one is correct.
      for (const [other, { good }] of part.answers.entries()) {
        if (good && other !== answer) {
          await make({ change: "good", part: index, answer: other, good: false }, "good");
        }
      }
    }
    await make({ change: "good", part: index, answer, good }, "good");
  }
  async function addAnswer() {
    if (part.part !== "question") return;
    const next = part.answers.length;
    if (await make({ change: "add_answer", part: index, good: false })) add(next);
  }
  async function removeAnswer(answer: number) {
    if (await make({ change: "remove_answer", part: index, answer })) add(answer - 1);
  }
  /** A number needs enough boxes. */
  async function find(field: HTMLInputElement) {
    const target = field.value;
    if (!(await make({ change: "target", part: index, target }, "target"))) {
      if (part.part === "question") field.value = part.target ?? "";
      return;
    }
    const [whole = "", decimals = ""] = target.trim().replace(/^[+-]/, "").split(/[.,]/);
    const count = whole.length + decimals.length;
    if (!isCode("decimals") && decimals.length !== Number(value("decimals") ?? 0)) {
      await set("decimals", decimals.length || null, "target");
    }
    if (!isCode("digits") && Number(value("digits") ?? 0) < count) await set("digits", count, "target");
    if (target.trim().startsWith("-") && value("sign") === false) await set("sign", null, "target");
  }
  const numbers = (text: string) =>
    text
      .split(/[;\s]+|,(?=\s)/)
      .filter(Boolean)
      .map((number) => Number(number.replace(",", ".")));
  function setScores(field: HTMLInputElement) {
    const scores = numbers(field.value);
    if (scores.length > 1 && scores.every(Number.isFinite)) void set("scores", scores);
    else field.value = scoresText();
  }
  const scoresText = () => {
    const scores = value("scores") ?? [0, 1];
    return Array.isArray(scores) ? scores.join(" ; ") : String(scores);
  };
  function setNumber(name: string, field: HTMLInputElement, least: number) {
    const text = field.value.trim();
    if (text === "") void set(name, null);
    else if (Number(text) >= least) void set(name, Number(text));
    else field.value = String(value(name) ?? "");
  }
  const layout = $derived.by(() => {
    if (value("layout") === "horizontal") return "line";
    const columns = value("columns");
    return typeof columns === "number" && columns > 1 ? String(columns) : "list";
  });
  async function setLayout(next: string) {
    const columns = Number(next);
    await set("layout", next === "line" ? "horizontal" : null, "layout");
    await set("columns", columns > 1 ? columns : null, "layout");
  }
  async function setGroup(field: HTMLSelectElement) {
    let group: string | null = field.value;
    if (group === "+") {
      group = freeName(t("edit-group-name"), editor.now?.outline.groups ?? []);
    }
    await make({ change: "group", part: index, group: group || null });
  }
  const names = $derived(
    parts.flatMap((other) => (other.part === "question" ? [other.name] : [])),
  );
  const textOf = (body: Piece[]) =>
    body.map((piece) => (piece.kind === "text" ? piece.text : "")).join("");
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<li
  class={["part", part.part, { selected: isSelected }]}
  data-part={index}
  onfocusin={() => (editor.selected = index)}
  onpointerdown={() => (editor.selected = index)}
>
  {#if part.part === "text"}
    <Rich
      pieces={part.body}
      label={t("edit-text")}
      version={editor.version}
        numbers={editor.numbers}
      use={(tools) => (editor.tools = tools)}
      change={(body, sender) => {
        // An empty text is no longer a part: it goes away with the button.
        if (body.length > 0) void editor.change({ change: "body", part: index, body }, `body ${index}`, sender);
      }}
    />
  {:else if part.part === "group"}
    <p class="group-line">
      {t(part.shuffle ? "edit-shuffle" : "edit-insert", { group: part.name })}
      {#if !part.shuffle && !isCode("count")}
        <label>
          {t("edit-count")}
          <input
            type="number"
            min="1"
            placeholder={t("edit-count-all")}
            value={value("count") ?? ""}
            onchange={(event) => setNumber("count", event.currentTarget, 1)}
          />
        </label>
      {/if}
    </p>
  {:else}
    <div class="question-line">
      <span class="number">{number}</span>
      <Rich
        pieces={part.body}
        label={t("edit-question-text")}
        version={editor.version}
        numbers={editor.numbers}
        use={(tools) => (editor.tools = tools)}
        change={(body, sender) => void editor.change({ change: "body", part: index, body }, `body ${index}`, sender)}
      />
    </div>
    {#if part.kind === "choice"}
      <ul class="answers">
        {#each part.answers as answer, place (place)}
          <li data-answer={place}>
            {#if answer.good === null}
              <span class="mark muted" title={t("edit-answer-code")}>#</span>
            {:else}
              <input
                type={isMultiple ? "checkbox" : "radio"}
                name={`good-${index}`}
                title={t("edit-good")}
                aria-label={`${t("edit-good")} : ${textOf(answer.body)}`}
                checked={answer.good}
                onchange={(event) => choose(place, event.currentTarget.checked)}
              />
            {/if}
            {#if answer.good === null}
              <code>{answer.body.map((piece) => ("code" in piece ? piece.code : "")).join("")}</code>
            {:else}
              <Rich
                pieces={answer.body}
                label={t("edit-answer", { number: place + 1 })}
                version={editor.version}
        numbers={editor.numbers}
                use={(tools) => (editor.tools = tools)}
                lines={false}
                change={(body, sender) =>
                  void editor.change({ change: "answer", part: index, answer: place, body }, `answer ${index} ${place}`, sender)}
                enter={addAnswer}
                leave={() => removeAnswer(place)}
              />
            {/if}
            {#if isSelected}
              {#if answer.good !== null && !answer.options.others.includes("scoring")}
                <input
                  class="scoring"
                  placeholder={t("edit-scoring-short")}
                  title={t("edit-answer-scoring")}
                  aria-label={t("edit-answer-scoring")}
                  value={option(answer.options, "scoring") ?? ""}
                  onchange={(event) =>
                    make({ change: "answer_scoring", part: index, answer: place, scoring: event.currentTarget.value.trim() || null })}
                />
              {/if}
              <button
                class="icon"
                disabled={place === 0}
                title={t("edit-up")}
                aria-label={t("edit-up")}
                onclick={() => make({ change: "move_answer", part: index, answer: place, to: place - 1 })}>↑</button
              >
              <button
                class="icon"
                title={t("edit-remove-answer")}
                aria-label={t("edit-remove-answer")}
                onclick={() => removeAnswer(place)}>✕</button
              >
            {/if}
          </li>
        {/each}
      </ul>
      {#if part.answers_inside}
        <p class="muted">{t("edit-answers-inside")}</p>
      {:else if isSelected}
        <button class="add" onclick={addAnswer}>+ {t("edit-add-answer")}</button>
      {/if}
    {:else if part.kind === "number"}
      <p class="fields">
        <label>
          {t("edit-target")}
          <input inputmode="decimal" value={part.target ?? ""} onchange={(event) => find(event.currentTarget)} />
        </label>
        {#if !isCode("approx")}
          <label title={t("edit-approx-hint")}>
            ±
            <input
              inputmode="decimal"
              aria-label={t("edit-approx")}
              placeholder="0"
              value={value("approx") ?? ""}
              onchange={(event) => {
                event.currentTarget.value = event.currentTarget.value.replace(",", ".");
                setNumber("approx", event.currentTarget, 0);
              }}
            />
          </label>
        {/if}
        {#if !isCode("digits")}
          <label>
            {t("edit-digits")}
            <input type="number" min="1" max="20" value={value("digits") ?? ""} onchange={(event) => setNumber("digits", event.currentTarget, 1)} />
          </label>
        {/if}
        {#if !isCode("sign")}
          <label class="check">
            <input type="checkbox" checked={value("sign") !== false} onchange={(event) => set("sign", event.currentTarget.checked ? null : false)} />
            {t("edit-sign")}
          </label>
        {/if}
      </p>
    {:else}
      <p class="fields">
        {#if !isCode("lines")}
          <label>
            {t("edit-lines")}
            <input type="number" min="1" max="60" value={value("lines") ?? 1} onchange={(event) => setNumber("lines", event.currentTarget, 1)} />
          </label>
        {/if}
        {#if !isCode("scores")}
          <label title={t("edit-scores-hint")}>
            {t("edit-scores")}
            <input value={scoresText()} onchange={(event) => setScores(event.currentTarget)} />
          </label>
        {/if}
      </p>
    {/if}
    {#if isSelected}
      <div class="fields options">
        {#if part.kind === "choice"}
          {#if !isCode("multiple")}
            <label class="check">
              <input type="checkbox" checked={isMultiple} onchange={(event) => set("multiple", event.currentTarget.checked || null)} />
              {t("edit-multiple")}
            </label>
          {/if}
          {#if !isCode("shuffle")}
            <label class="check">
              <input type="checkbox" checked={value("shuffle") === false} onchange={(event) => set("shuffle", event.currentTarget.checked ? false : null)} />
              {t("edit-in-order")}
            </label>
          {/if}
          {#if !isCode("layout") && !isCode("columns")}
            <label>
              {t("edit-layout")}
              <select value={layout} onchange={(event) => setLayout(event.currentTarget.value)}>
                <option value="list">{t("edit-layout-list")}</option>
                <option value="line">{t("edit-layout-line")}</option>
                {#each ["2", "3", "4"] as columns (columns)}
                  <option value={columns}>{t("edit-layout-columns", { count: Number(columns) })}</option>
                {/each}
                {#if Number(layout) > 4}
                  <option value={layout}>{t("edit-layout-columns", { count: Number(layout) })}</option>
                {/if}
              </select>
            </label>
          {/if}
        {/if}
        <label>
          {t("edit-group")}
          <select
            disabled={!part.movable}
            value={part.group ?? ""}
            onchange={(event) => setGroup(event.currentTarget)}
          >
            <option value="">{t("edit-group-none")}</option>
            {#each editor.now?.outline.groups ?? [] as group (group)}
              <option value={group}>{group}</option>
            {/each}
            <option value="+">{t("edit-group-new")}</option>
          </select>
        </label>
        <label title={t("edit-name-hint")}>
          {t("edit-name")}
          <input
            value={part.name}
            onchange={async (event) => {
              const field = event.currentTarget;
              const name = field.value.trim();
              if (!(await make({ change: "name", part: index, name }))) field.value = part.name;
            }}
          />
        </label>
        {#if !isCode("scoring")}
          <label title={t("edit-scoring-hint")}>
            {t("edit-scoring")}
            <input
              placeholder={t("edit-scoring-default")}
              value={value("scoring") ?? ""}
              onchange={(event) => set("scoring", event.currentTarget.value.trim() || null)}
            />
          </label>
        {/if}
      </div>
    {/if}
  {/if}
  {#if isSelected}
    <div class="actions">
      {#if part.part === "question" && part.movable}
        <button onclick={() => make({ change: "duplicate", part: index, name: freeName(part.name, names) })}>
          {t("edit-duplicate")}
        </button>
      {/if}
      <button class="icon" disabled={!isMovable(index - 1)} title={t("edit-up")} aria-label={t("edit-up")} onclick={() => make({ change: "move", part: index, to: index - 1 })}>↑</button>
      <button class="icon" disabled={!isMovable(index + 1)} title={t("edit-down")} aria-label={t("edit-down")} onclick={() => make({ change: "move", part: index, to: index + 1 })}>↓</button>
      <button onclick={() => make({ change: "remove", part: index })}>{t("edit-remove")}</button>
    </div>
  {/if}
</li>

<style>
  .part {
    /* Above the buttons that add questions. */
    scroll-margin-bottom: 5rem;
    position: relative;
    display: grid;
    gap: 0.4rem;
    min-width: 0;
    padding: 0.6rem 0.75rem;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
  }
  .part.text,
  .part.group {
    border-color: transparent;
    background: none;
  }
  .part.selected {
    border-color: var(--accent);
  }
  .question-line,
  .answers li {
    display: flex;
    gap: 0.4rem;
    align-items: start;
  }
  .number {
    flex: none;
    min-width: 1.6rem;
    padding: 0.3rem 0;
    font-weight: 600;
    color: var(--muted);
    text-align: right;
  }
  .answers {
    display: grid;
    gap: 0.1rem;
    margin: 0;
    padding: 0 0 0 1.6rem;
    list-style: none;
  }
  .answers input[type="radio"],
  .answers input[type="checkbox"],
  .mark {
    flex: none;
    width: 1.1rem;
    height: 1.1rem;
    margin: 0.4rem 0 0;
    accent-color: var(--accent);
  }
  code {
    flex: 1;
    padding: 0.3rem 0.5rem;
    overflow-wrap: anywhere;
  }
  .scoring {
    flex: none;
    width: 6rem;
  }
  .icon {
    flex: none;
    padding: 0.2rem 0.5rem;
    border-color: transparent;
    background: none;
  }
  .icon:hover:not(:disabled) {
    background: var(--selected);
  }
  .add {
    justify-self: start;
    margin-left: 2.9rem;
    border-style: dashed;
  }
  .fields,
  .actions,
  .group-line {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1.1rem;
    align-items: center;
    margin: 0;
  }
  .fields {
    padding-left: 2.1rem;
  }
  .options {
    padding-top: 0.5rem;
    border-top: 1px solid var(--border);
  }
  .actions {
    justify-content: end;
    gap: 0.4rem;
  }
  .group-line {
    color: var(--muted);
  }
  label {
    display: flex;
    gap: 0.4rem;
    align-items: center;
  }
  input:not([type="checkbox"], [type="radio"]) {
    width: 7.5rem;
    padding: 0.25rem 0.5rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    font: inherit;
    color: inherit;
    background: var(--background);
  }
  input[type="number"] {
    width: 5.6rem !important;
  }
</style>
