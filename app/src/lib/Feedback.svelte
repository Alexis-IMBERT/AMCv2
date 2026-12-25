<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import { openIssue, report } from "./feedback";
  import { t } from "./i18n.svelte";

  let isOpen = $state(false);
  let title = $state("");
  let text = $state("");
  let details = $state("");
  let error = $state("");
  let done = $state<"copied" | "opened" | "too-long" | null>(null);
  const body = $derived(`${text.trim()}\n\n\`\`\`text\n${details.trim()}\n\`\`\`\n`);
  const isEmpty = $derived(!title.trim() && !text.trim());

  async function open() {
    error = "";
    done = null;
    isOpen = true;
    try {
      details = await report();
    } catch (reason) {
      error = String(reason);
    }
  }
  function copy(content: string): boolean {
    // The dialog makes the rest of the page inert.
    const holder = document.querySelector("dialog[open]") ?? document.body;
    const area = document.createElement("textarea");
    area.value = content;
    holder.append(area);
    area.select();
    const isCopied = document.execCommand("copy");
    area.remove();
    return isCopied;
  }
  function copyAll(result: "copied" | "too-long") {
    error = "";
    done = null;
    if (copy(`${title.trim()}\n\n${body}`)) done = result;
    else error = t(result === "too-long" ? "feedback-opened-not-copied" : "feedback-not-copied");
  }
  async function publish() {
    error = "";
    try {
      if (await openIssue(title.trim(), body)) done = "opened";
      else copyAll("too-long");
    } catch (reason) {
      error = String(reason);
    }
  }
</script>

<button type="button" onclick={open}>{t("feedback")}</button>
{#if isOpen}
  <Dialog title={t("feedback")} close={() => (isOpen = false)}>
    <form onsubmit={(event) => event.preventDefault()}>
      <p class="notice">{t("feedback-public")}</p>
      <label>{t("feedback-title")} <input type="text" bind:value={title} /></label>
      <label>
        {t("feedback-text")}
        <textarea rows="7" bind:value={text}></textarea>
      </label>
      <label>
        {t("feedback-details")}
        <textarea class="details" rows="10" spellcheck="false" bind:value={details}></textarea>
      </label>
      <p class="muted">{t("feedback-details-hint")}</p>
      <div class="row">
        <button type="button" class="primary" disabled={isEmpty} onclick={publish}>
          {t("feedback-issue")}
        </button>
        <button type="button" disabled={isEmpty} onclick={() => copyAll("copied")}>{t("feedback-copy")}</button>
      </div>
      <p class="muted">{t("feedback-issue-hint")}</p>
      {#if done}<p role="status">{t(`feedback-${done}`)}</p>{/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </form>
  </Dialog>
{/if}

<style>
  form {
    display: grid;
    gap: 0.9rem;
    align-content: start;
    height: 100%;
    padding: 1.2rem;
    overflow: auto;
  }
  label {
    display: grid;
    gap: 0.3rem;
  }
  input,
  textarea {
    width: 100%;
    padding: 0.4rem 0.6rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    font: inherit;
    color: inherit;
    background: var(--surface);
    resize: vertical;
  }
  .details {
    font-family: ui-monospace, monospace;
    font-size: 0.85rem;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
  }
</style>
