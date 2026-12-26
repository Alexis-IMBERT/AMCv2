// Long work on a project. It goes on when another tab is shown: its state is
// kept here, and only one at a time may change the project.
import { SvelteSet } from "svelte/reactivity";
import { settled } from "./changes";
import * as core from "./core";
import { language, t } from "./i18n.svelte";
import { noAccount, storeAccount, storedAccount, storedMessage, storeMessage } from "./mail";

const running = new SvelteSet<string>();

/** Whether some work is changing the project. */
export const isBusy = (project: string) => running.has(project);
/** The same, for any project: the application must not stop. */
export const isWorking = () => running.size > 0;

/** Runs `action`, unless other work is changing the project. */
export async function exclusive<T>(project: string, action: () => Promise<T>): Promise<T> {
  if (running.has(project)) throw t("busy"); // As the errors of the core.
  running.add(project);
  try {
    // The boxes changed before must be stored in the project as it is now.
    await settled();
    return await action();
  } finally {
    running.delete(project);
  }
}

/** The end of the output of LaTeX is what explains an error. */
const LINES = 400;

export class Preparation {
  subject = $state.raw<core.Subject | null>(null);
  busy = $state(false);
  done = $state(false);
  error = $state("");
  strategyError = $state("");
  question = $state<"commands" | "captured" | "previous" | null>(null);
  converting = $state(false);
  /** Whether the translation needs programs that the user has not allowed. */
  convertQuestion = $state(false);
  converted = $state.raw<core.Converted | null>(null);
  /** Number of times so far: the pages that were read may be erased. */
  finished = $state(0);
  log = $state.raw<string[]>([]);
  #choices: Parameters<typeof core.prepare>[1] = { allowCommands: false, previous: null };

  constructor(readonly project: string) {}

  async load() {
    try {
      this.subject = await core.subject(this.project);
    } catch (reason) {
      this.error = String(reason);
    }
  }
  start() {
    this.#choices = { allowCommands: false, previous: null };
    return this.#prepare();
  }
  allowCommands() {
    this.#choices.allowCommands = true;
    return this.#prepare();
  }
  replaceSubject(previous: "keep" | "replace") {
    this.#choices.previous = previous;
    return this.#prepare();
  }
  /** Translates the source, which does not change, to Typst. */
  async convert(allowCommands = false) {
    if (this.converting) return;
    this.converting = true;
    this.convertQuestion = this.done = false;
    this.converted = null;
    this.error = "";
    this.log = [];
    try {
      const convert = () => core.convertSource(this.project, allowCommands, this.#line);
      this.converted = await exclusive(this.project, convert);
      this.subject = this.converted.subject;
    } catch (reason) {
      const { code, message } = core.failure(reason);
      if (code === "commands") this.convertQuestion = true;
      else this.error = message;
    } finally {
      this.converting = false;
    }
  }
  async useSource(name: string) {
    this.error = "";
    this.done = false;
    try {
      const use = () => core.useSource(this.project, name);
      this.subject = await exclusive(this.project, use);
    } catch (reason) {
      this.error = String(reason);
    }
  }
  #line = (line: string) => {
    this.log = [...this.log.slice(1 - LINES), line];
  };
  async #prepare() {
    if (this.busy) return;
    this.busy = true;
    this.done = false;
    this.question = null;
    this.error = this.strategyError = "";
    this.log = [];
    try {
      const prepare = () => core.prepare(this.project, this.#choices, this.#line);
      const { subject, strategy_error } = await exclusive(this.project, prepare);
      this.subject = subject;
      this.strategyError = strategy_error ?? "";
      this.done = true;
      this.finished += 1;
    } catch (reason) {
      const { code, message } = core.failure(reason);
      if (code === "commands" || code === "captured" || code === "previous") this.question = code;
      else if (code === "same") this.error = t("same-subject", { error: message });
      else this.error = message;
    } finally {
      this.busy = false;
    }
  }
}

export class ScanImport {
  busy = $state(false);
  /** Whether the user must tell if sheets were photocopied. */
  asking = $state(false);
  error = $state("");
  result = $state.raw<core.Imported | null>(null);
  /** Number of imports so far: what was read before may have changed. */
  finished = $state(0);
  #files: string[] = [];

  constructor(readonly project: string) {}

  start(files: string[]) {
    this.#files = files;
    return this.read(null);
  }
  async read(photocopied: boolean | null) {
    if (this.busy) return;
    this.busy = true;
    this.asking = false;
    this.error = "";
    this.result = null;
    try {
      const read = () => core.importScans(this.project, this.#files, photocopied);
      this.result = await exclusive(this.project, read);
    } catch (reason) {
      const { code, message } = core.failure(reason);
      if (code === "photocopies") this.asking = true;
      else this.error = message;
    } finally {
      this.busy = false;
      // Some scans may have been read before an error.
      if (!this.asking) this.finished += 1;
    }
  }
}

export type Format = "ods" | "csv" | "pdf";

export class Files {
  busy = $state<Format | "annotate" | null>(null);
  error = $state("");
  exported = $state.raw<core.Export | null>(null);
  annotated = $state.raw<core.Annotated | null>(null);

  constructor(readonly project: string) {}

  export(format: Format, absent: boolean) {
    this.exported = null;
    return this.#run(format, async () => {
      this.exported = await core.exportMarks(this.project, format, absent, language());
    });
  }
  annotate() {
    this.annotated = null;
    return this.#run("annotate", async () => {
      this.annotated = await core.annotate(this.project, language());
    });
  }
  async #run(what: Format | "annotate", action: () => Promise<void>) {
    this.busy = what;
    this.error = "";
    try {
      await exclusive(this.project, action);
    } catch (reason) {
      this.error = String(reason);
    } finally {
      this.busy = null;
    }
  }
}

export const mailSteps = ["configure", "check", "send"] as const;
export type MailStep = (typeof mailSteps)[number];

export class Mailing {
  account = $state<core.MailAccount>({ ...noAccount });
  message = $state<core.MailText>({ column: null, subject: "", text: "", html: false });
  /** Kept until the application is closed, and never stored. */
  password = $state("");
  step = $state<MailStep>("configure");
  again = $state(false);
  columns = $state.raw<string[]>([]);
  loaded = $state(false);
  busy = $state<"prepare" | "test" | "send" | null>(null);
  stopping = $state(false);
  /** Whether the user must confirm the sending. */
  asking = $state(false);
  tested = $state(false);
  /** Whether the user gave up the test. */
  abandoned = $state(false);
  /** Whether AMC has the password of the server. */
  amcPassword = $state(false);
  error = $state("");
  /** What will be sent, or what was. */
  mails = $state.raw<core.Mails | null>(null);
  sent = $state(false);
  progress = $state(0);
  #prepared = $state("");
  #current = $derived(
    // The delay can still be chosen before the sending.
    JSON.stringify([{ ...this.account, delay: 0 }, this.message, this.again]),
  );
  /** Whether the user must give the password first. */
  needsPassword = $derived(
    !this.account.sendmail &&
      this.account.user.trim() !== "" &&
      !this.password &&
      !this.amcPassword,
  );
  /** Whether something changed since the emails were prepared. */
  changed = $derived(this.#current !== this.#prepared);

  /** Name of what can be stopped. */
  #work = "";

  constructor(readonly project: string) {}

  async load() {
    try {
      const { account, message, columns } = await core.mailDefaults(this.project, language());
      this.columns = columns;
      if (this.loaded) return;
      this.account = storedAccount() ?? account ?? { ...noAccount };
      this.message = storedMessage(this.project) ?? message;
      const { column } = this.message;
      if (column !== null && !columns.includes(column)) this.message.column = null;
      this.loaded = true;
    } catch (reason) {
      this.error = String(reason);
    }
  }
  prepare() {
    this.mails = null;
    this.asking = this.sent = this.tested = this.abandoned = false;
    return this.#run("prepare", async () => {
      const account = $state.snapshot(this.account);
      const message = $state.snapshot(this.message);
      const current = this.#current;
      const { again } = this;
      this.mails = await core.prepareMails(this.project, language(), { account, message, again });
      this.#prepared = current;
      this.amcPassword = await core.hasAmcPassword(this.project, account);
      storeAccount(account);
      storeMessage(this.project, message);
      this.step = "check";
    });
  }
  test(index: number) {
    this.tested = this.abandoned = this.stopping = false;
    this.#work = workName();
    return this.#run("test", async () => {
      await core.sendTestMail(this.project, this.#work, this.password || null, index);
      this.tested = true;
    });
  }
  send() {
    this.asking = this.stopping = this.tested = this.abandoned = false;
    this.progress = 0;
    this.#work = workName();
    return this.#run("send", async () => {
      const progress = () => (this.progress += 1);
      try {
        const { project, password } = this;
        const { delay } = this.account;
        storeAccount($state.snapshot(this.account));
        this.mails = await core.sendMails(project, this.#work, password || null, delay, progress);
        this.sent = true;
      } catch (reason) {
        // What was sent is only known after they are prepared again.
        if (this.progress > 0) this.mails = null;
        throw reason;
      }
    });
  }
  stop() {
    this.stopping = true;
    return core.stop(this.#work);
  }
  async #run(what: "prepare" | "test" | "send", action: () => Promise<void>) {
    if (this.busy) return;
    this.busy = what;
    this.error = "";
    try {
      await exclusive(this.project, action);
    } catch (reason) {
      const { code, message } = core.failure(reason);
      if (code === "password") this.error = t("mail-no-password");
      else if (code === "host") this.error = t("mail-unknown-host", { host: this.account.host });
      else if (code === "stopped") this.abandoned = true;
      else this.error = message;
    } finally {
      this.busy = null;
    }
  }
}

export const sides = ["two-sided-long-edge", "two-sided-short-edge", "one-sided"] as const;

export class Printing {
  choices = $state.raw<core.PrintChoices | null>(null);
  /** Name of the printer, or nothing for a folder. */
  printer = $state("");
  sides = $state<string>(sides[0]);
  first = $state<number | null>(null);
  last = $state<number | null>(null);
  answerSheet = $state<core.AnswerSheet>("standard");
  busy = $state(false);
  stopping = $state(false);
  /** Whether the user stopped before the last sheet. */
  interrupted = $state(false);
  progress = $state(0);
  error = $state("");
  /** What the user must confirm, and the folder if the files go there. */
  asking = $state.raw<{ kind: "print" | "replace"; folder: string } | null>(null);
  printed = $state.raw<core.Printed | null>(null);
  count = $derived(Math.max(0, (this.last ?? 0) - (this.first ?? 0) + 1));
  valid = $derived.by(() => {
    const { choices, first, last } = this;
    const whole = Number.isInteger(first) && Number.isInteger(last);
    if (!choices || !whole || first === null || last === null) return false;
    return choices.first_sheet <= first && first <= last && last <= choices.last_sheet;
  });

  /** Name of what can be stopped. */
  #work = "";

  constructor(readonly project: string) {}

  async load() {
    if (this.busy) return;
    try {
      const before = this.choices;
      const choices = await core.printChoices(this.project);
      this.choices = choices;
      // Another subject may have been made since.
      if (
        before?.first_sheet !== choices.first_sheet ||
        before.last_sheet !== choices.last_sheet
      ) {
        this.first = choices.first_sheet;
        this.last = choices.last_sheet;
        this.printed = null;
        this.asking = null;
      }
      const printers = choices.printers ?? [];
      // The chosen printer may be gone.
      if (before && (!this.printer || printers.some(({ name }) => name === this.printer))) return;
      const preferred = printers.find(({ name }) => name === choices.preferred);
      this.printer = (preferred ?? printers.find((printer) => printer.default))?.name ?? "";
      if (preferred && sides.some((other) => other === choices.preferred_sides)) {
        this.sides = choices.preferred_sides ?? this.sides;
      }
      if (before) this.asking = null;
      else this.answerSheet = choices.answer_sheet;
    } catch (reason) {
      this.error = String(reason);
    }
  }
  async start(folder: string, replace: boolean) {
    const { first, last, answerSheet, printer: name, sides } = this;
    if (this.busy || !this.valid || first === null || last === null) return;
    this.busy = true;
    this.stopping = this.interrupted = false;
    this.asking = this.printed = null;
    this.error = "";
    this.progress = 0;
    this.#work = workName();
    const target = folder ? { folder: { path: folder, replace } } : { printer: { name, sides } };
    const choices = { target, first, last, answerSheet };
    const progress = () => (this.progress += 1);
    try {
      const print = () => core.printSheets(this.project, this.#work, language(), choices, progress);
      const count = this.count;
      this.printed = await exclusive(this.project, print);
      this.interrupted = this.stopping && this.printed.sheets.length < count;
    } catch (reason) {
      const { code, message } = core.failure(reason);
      if (code === "other_file") this.asking = { kind: "replace", folder };
      this.error = code === "other_file" ? "" : message;
    } finally {
      this.busy = false;
    }
  }
  stop() {
    this.stopping = true;
    return core.stop(this.#work);
  }
}

export class Settings {
  stored = $state.raw<core.ProjectSettings | null>(null);
  /** As the user sees them. What is not saved stays when another tab is shown. */
  values = $state<Record<string, string>>({});
  busy = $state(false);
  saved = $state(false);
  error = $state("");
  /** Name of the option that was refused. */
  wrong = $state("");
  /** Number of times they were saved: what was shown before may have changed. */
  finished = $state(0);

  constructor(readonly project: string) {}

  // Not a derived value: it stayed the same after a save, once the tab had been
  // left and shown again.
  get changed(): string[] {
    const { stored, values } = this;
    return stored ? Object.keys(values).filter((name) => values[name] !== stored.values[name]) : [];
  }

  async load() {
    if (this.busy) return;
    this.saved = false;
    try {
      const stored = await core.settings(this.project, language());
      this.values = { ...stored.values, ...this.#changes() };
      this.stored = stored;
    } catch (reason) {
      this.error = String(reason);
    }
  }
  set(name: string, value: string) {
    this.values[name] = value;
    this.saved = false;
    if (this.wrong === name) this.wrong = "";
  }
  cancel() {
    this.values = { ...this.stored?.values };
    this.wrong = this.error = "";
  }
  async save() {
    if (this.busy) return;
    this.busy = true;
    this.saved = false;
    this.wrong = this.error = "";
    try {
      const save = () => core.saveSettings(this.project, language(), this.#changes());
      this.stored = await exclusive(this.project, save);
      this.values = { ...this.stored.values };
      this.saved = true;
      this.finished += 1;
    } catch (reason) {
      const { code, message } = core.failure(reason);
      if (code === "setting") this.wrong = message;
      else this.error = message;
    } finally {
      this.busy = false;
    }
  }
  #changes = () =>
    Object.fromEntries(this.changed.map((name) => [name, this.values[name] ?? ""]));
}

/** Another one each time. Old versions of macOS have no `crypto.randomUUID`. */
const workName = () => `${Date.now()}-${Math.random()}`;

/** Keeps one object for each project. */
function kept<T>(create: (project: string) => T): (project: string) => T {
  const all = new Map<string, T>();
  return (project) => {
    const work = all.get(project) ?? create(project);
    all.set(project, work);
    return work;
  };
}

export const preparation = kept((project) => new Preparation(project));
export const files = kept((project) => new Files(project));
export const mailing = kept((project) => new Mailing(project));
export const printing = kept((project) => new Printing(project));
export const projectSettings = kept((project) => new Settings(project));
export const scanImport = kept((project) => new ScanImport(project));
