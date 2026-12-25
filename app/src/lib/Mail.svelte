<script lang="ts">
  import { onMount, untrack } from "svelte";
  import type { Mail } from "./core";
  import { language, t } from "./i18n.svelte";
  import { accountProblem } from "./mail";
  import { sheetName } from "./pages";
  import { isBusy, mailing, mailSteps } from "./work.svelte";

  let { project }: { project: string } = $props();

  const securities = ["starttls", "tls", "none"] as const;
  const work = untrack(() => mailing(project));
  let editing = $state(false);
  let shown = $state(0);
  const busy = $derived(isBusy(project));
  const problem = $derived(accountProblem(work.account));
  const list = $derived(work.mails?.mails ?? []);
  const mail = $derived<Mail | undefined>(list[shown]);
  const count = $derived((state: Mail["state"]) => list.filter((m) => m.state === state).length);
  const notSent = $derived(work.mails?.not_sent ?? []);
  const reasons = $derived(
    [...new Set(notSent.map(({ reason }) => reason))].map((reason) => ({
      reason,
      sheets: notSent.filter((sheet) => sheet.reason === reason),
    })),
  );

  const isPreviewed = $derived(work.step === "check" || (work.step === "send" && work.sent));
  function onkeydown(event: KeyboardEvent) {
    const target = event.target as HTMLElement;
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return;
    if (!isPreviewed || target.closest("input, textarea, select, dialog")) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    if (!list[shown + step]) return;
    shown += step;
    document.getElementById(`mail-${shown}`)?.scrollIntoView({ block: "nearest" });
  }
  function prepare(event: SubmitEvent) {
    event.preventDefault();
    shown = 0;
    if (problem) editing = true;
    else void work.prepare();
  }
  onMount(async () => {
    await work.load();
    editing ||= work.loaded && problem !== null;
  });
</script>

<svelte:window {onkeydown} />

{#snippet preview()}
  {#if list.length > 1}<p class="muted">{t("mail-keys")}</p>{/if}
  <div class="preview">
    <ul>
      {#each list as { student, copy, name, to, state }, index (`${student}:${copy}`)}
        <li id={`mail-${index}`}>
          <button aria-current={index === shown} onclick={() => (shown = index)}>
            <span>{name}</span>
            <span class="muted">{to}</span>
            {#if state !== "ready"}
              <span class={{ error: state === "failed" }}>{t(`mail-state-${state}`)}</span>
            {/if}
          </button>
        </li>
      {/each}
    </ul>
    {#if mail}
      <article>
        <p class="muted">{t("sheet", { sheet: sheetName(mail) })}</p>
        {#if mail.reason}<p class="error">{mail.reason}</p>{/if}
        <p><strong>{mail.subject}</strong></p>
        <p class="path">{mail.text}</p>
        <p class="muted path">
          {t("mail-files", { files: ["corrected.pdf", ...(work.mails?.attachments ?? [])].join("\n") })}
        </p>
      </article>
    {/if}
  </div>
{/snippet}

<section>
  <nav aria-label={t("tab-mail")} data-guide="mail-steps">
    {#each mailSteps as step, index (step)}
      <button
        aria-current={work.step === step ? "step" : undefined}
        disabled={(step !== "configure" && !work.mails) || work.busy !== null}
        onclick={() => (work.step = step)}
      >
        {index + 1}. {t(`mail-step-${step}`)}
      </button>
    {/each}
  </nav>
  {#if work.error}<p class="error" role="alert">{work.error}</p>{/if}

  {#if work.step === "configure" && work.loaded}
    <form onsubmit={prepare}>
      <h2>{t("mail-account")}</h2>
      {#if !editing}
        <div class="row">
          <span class="path">
            {work.account.sendmail
              ? t("mail-by-sendmail", { sender: work.account.sender })
              : t("mail-by-server", { sender: work.account.sender, host: work.account.host })}
          </span>
          <button type="button" disabled={busy} onclick={() => (editing = true)}>{t("mail-change")}</button>
        </div>
      {:else}
        <fieldset disabled={busy}>
          <label>
            {t("mail-sender")}
            <input type="text" placeholder="Zoé <zoe@example.org>" bind:value={work.account.sender} />
          </label>
          <label>
            {t("mail-transport")}
            <select bind:value={work.account.sendmail}>
              <option value={false}>{t("mail-smtp")}</option>
              <option value={true}>{t("mail-sendmail")}</option>
            </select>
          </label>
          {#if !work.account.sendmail}
            <label>
              {t("mail-host")}
              <input type="text" placeholder="smtp.example.org" bind:value={work.account.host} />
            </label>
            <label>
              {t("mail-security")}
              <select bind:value={work.account.security}>
                {#each securities as security (security)}
                  <option value={security}>{t(`mail-security-${security}`)}</option>
                {/each}
              </select>
            </label>
            <label>
              {t("mail-port")}
              <input
                type="number"
                min="1"
                max="65535"
                placeholder={{ starttls: "587", tls: "465", none: "25" }[work.account.security]}
                bind:value={() => work.account.port, (port) => (work.account.port = port ?? null)}
              />
            </label>
            <label>
              {t("mail-user")}
              <input type="text" autocomplete="off" bind:value={work.account.user} />
            </label>
          {/if}
          <label>{t("mail-cc")} <input type="text" bind:value={work.account.cc} /></label>
          <label>{t("mail-bcc")} <input type="text" bind:value={work.account.bcc} /></label>
          {#if problem}
            <p class="notice">{t(problem)}</p>
          {:else}
            <button type="button" onclick={() => (editing = false)}>{t("mail-done")}</button>
          {/if}
        </fieldset>
      {/if}
      <p class="muted">{t("mail-password-later")}</p>

      <h2>{t("mail-message")}</h2>
      <fieldset disabled={busy}>
        <label>
          {t("mail-column")}
          <select bind:value={work.message.column}>
            <option value={null}>{t("mail-column-auto")}</option>
            {#each work.columns as column (column)}<option value={column}>{column}</option>{/each}
          </select>
        </label>
        <label>{t("mail-subject")} <input type="text" bind:value={work.message.subject} /></label>
        <label class="text">
          {t("mail-text")}
          <textarea rows="6" bind:value={work.message.text}></textarea>
        </label>
        <p class="muted">{t("mail-codes")}</p>
        <label class="option"><input type="checkbox" bind:checked={work.message.html} /> {t("mail-html")}</label>
        <label class="option"><input type="checkbox" bind:checked={work.again} /> {t("mail-again")}</label>
      </fieldset>
      <div class="row">
        <button class="primary" disabled={busy}>
          {work.busy === "prepare" ? t("mail-preparing") : t("mail-prepare")}
        </button>
        <span class="muted">{t("mail-prepare-hint")}</span>
      </div>
    </form>
  {:else if work.step === "check" && work.mails}
    <div class="check">
      {#if list.length === 0}
        <p class="notice">{t(work.sent ? "mail-result" : "mail-nothing")}</p>
      {:else}
        <p>{t("mail-check", { count: list.length })}</p>
        {@render preview()}
      {/if}
      <div class="reasons">
        {#each reasons as { reason, sheets } (reason)}
          <details open={list.length === 0}>
            <summary>{t(`mail-reason-${reason}`, { count: sheets.length })}</summary>
            <p class="path">
              {new Intl.ListFormat(language(), { type: "unit" }).format(
                sheets.map((sheet) => sheetName(sheet) + (sheet.address ? ` (${sheet.address})` : "")),
              )}
            </p>
          </details>
        {/each}
      </div>
      <div class="row">
        <button onclick={() => (work.step = "configure")}>{t("mail-back")}</button>
        <button class="primary" disabled={list.length === 0} onclick={() => (work.step = "send")}>
          {t("mail-next")}
        </button>
      </div>
    </div>
  {:else if work.step === "send" && work.mails}
    {#if work.sent}
      <p role="status">
        {t("mail-sent-count", { count: count("sent") })}
        {#if count("failed")}{t("mail-failed-count", { count: count("failed") })}{/if}
      </p>
      {#if work.mails.stopped}
        <p class="notice">
          {work.stopping
            ? t("mail-stopped", { count: count("ready") })
            : t("mail-stopped-error", { count: count("ready"), error: work.mails.stopped })}
        </p>
      {/if}
      {@render preview()}
    {:else if work.busy === "send"}
      <div class="row">
        <progress max={list.length} value={work.progress}></progress>
        <span role="status">{t("mail-sending", { done: work.progress, count: list.length })}</span>
        <button disabled={work.stopping} onclick={() => work.stop()}>{t("mail-stop")}</button>
      </div>
    {:else if work.changed}
      <p class="notice">{t("mail-changed")}</p>
      <button onclick={() => (work.step = "configure")}>{t("mail-back")}</button>
    {:else}
      <p>
        {t("mail-ready", { count: list.length, sender: work.mails.sender })}
      </p>
      <fieldset disabled={busy || work.asking}>
        <label>
          {t("mail-delay")}
          <input
            type="number"
            min="0"
            step="any"
            bind:value={() => work.account.delay, (delay) => (work.account.delay = delay ?? 0)}
          />
        </label>
        {#if work.account.delay > 0 && list.length > 1}
          <p class="muted">
            {t("mail-duration", { minutes: Math.ceil((work.account.delay * (list.length - 1)) / 60) })}
          </p>
        {/if}
        {#if !work.account.sendmail && work.account.user.trim()}
          <label>
            {t("mail-password")}
            <input
              type="password"
              autocomplete="off"
              disabled={busy}
              placeholder={work.amcPassword ? t("mail-password-amc") : ""}
              bind:value={work.password}
            />
          </label>
          <p class={work.needsPassword ? "notice" : "muted"}>
            {t(work.needsPassword ? "mail-no-password" : "mail-password-hint")}
          </p>
        {/if}
      </fieldset>
      {#if work.asking}
        <div class="notice" role="alertdialog" aria-label={t("mail-send", { count: list.length })}>
          <p>{t("mail-question", { count: list.length, sender: work.mails.sender })}</p>
          {#if work.mails.cc || work.mails.bcc}
            <p>
              {t("mail-question-copies", {
                addresses: [work.mails.cc, work.mails.bcc].filter(Boolean).join(", "),
              })}
            </p>
          {/if}
          <button disabled={busy} onclick={() => work.send()}>{t("mail-send", { count: list.length })}</button>
          <button onclick={() => (work.asking = false)}>{t("cancel")}</button>
        </div>
      {:else}
        <div class="row">
          <button disabled={busy} onclick={() => (work.step = "check")}>{t("mail-back")}</button>
          <button disabled={busy || work.needsPassword} onclick={() => work.test(shown)}>
            {t("mail-test")}
          </button>
          <button
            class="primary"
            disabled={busy || work.needsPassword || list.length === 0 || !(work.account.delay >= 0)}
            onclick={() => (work.asking = true)}
          >
            {t("mail-send", { count: list.length })}
          </button>
        </div>
        {#if work.busy === "test"}
          <div class="row">
            <progress></progress>
            <span role="status">
              {work.account.sendmail ? t("mail-testing") : t("mail-testing-server", { host: work.account.host })}
            </span>
            <button disabled={work.stopping} onclick={() => work.stop()}>{t("cancel")}</button>
          </div>
        {/if}
        {#if work.abandoned}<p class="notice" role="status">{t("mail-test-abandoned")}</p>{/if}
        {#if work.tested}<p role="status">{t("mail-tested", { sender: work.mails.sender })}</p>{/if}
      {/if}
    {/if}
  {/if}
</section>

<style>
  section,
  form,
  fieldset {
    display: grid;
    gap: 0.9rem;
    justify-items: start;
    min-width: 0;
  }
  section {
    grid-auto-rows: max-content;
    /* Not a fixed height: the space at the end would be hidden by a long form. */
    min-height: 100%;
    padding: 1.2rem 1.5rem 3rem;
  }
  form,
  fieldset {
    max-width: 60rem;
  }
  nav {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  nav button[aria-current] {
    color: var(--accent);
    border-color: var(--accent);
    background: var(--selected);
  }
  /* The emails take all the room that is left. */
  .check {
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
    width: 100%;
    height: calc(100vh - 14rem);
    min-height: 24rem;
  }
  .check .preview {
    flex: 1;
    min-height: 0;
  }
  .reasons {
    max-height: 12rem;
    overflow: auto;
  }
  form,
  fieldset {
    width: 100%;
    margin: 0;
    padding: 0;
    border: 0;
  }
  h2:not(:first-child) {
    margin-top: 0.75rem;
  }
  label:not(.option) {
    display: grid;
    grid-template-columns: 14rem minmax(0, 24rem);
    gap: 1rem;
    align-items: center;
  }
  label.text {
    grid-template-columns: 14rem minmax(0, 36rem);
    align-items: start;
    width: 100%;
  }
  input:not([type="checkbox"]),
  textarea {
    width: 100%;
    font: inherit;
    padding: 0.4rem 0.6rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    color: inherit;
    background: var(--surface);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem 1rem;
    align-items: center;
  }
  .path,
  .error,
  .notice {
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
  .preview {
    display: grid;
    grid-template-columns: 20rem minmax(0, 1fr);
    width: 100%;
    height: 26rem;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
  }
  ul {
    margin: 0;
    padding: 0.4rem;
    overflow: auto;
    list-style: none;
    border-right: 1px solid var(--border);
  }
  li button {
    display: grid;
    width: 100%;
    text-align: left;
    overflow-wrap: anywhere;
    border-color: transparent;
  }
  li button[aria-current="true"] {
    background: var(--selected);
  }
  article {
    display: grid;
    gap: 0.75rem;
    align-content: start;
    padding: 1rem;
    overflow: auto;
  }
</style>
