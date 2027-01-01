// A source while the user changes it. The core makes each change: the window only
// keeps the texts, before and after.
import * as core from "./core";
import { t } from "./i18n.svelte";
import { store, stored } from "./storage";

interface Moment {
  source: string;
  outline: core.Outline;
}

/** What the field in use can do. */
export interface Tools {
  style: (name: "bold" | "italic") => void;
  add: (kind: "math" | "code") => void;
  /** How many letters are after the cursor. */
  after: () => number;
  /** Gives the last letters to the editor. */
  send: () => void;
}

/** The field that sends its text. */
export interface Sender {
  /** Numbers of the parts when the user wrote in it. */
  numbers: number;
  /** Whether the user has written since. The field then sends all its text again. */
  isAhead: () => boolean;
  /** The same for all that a field sends. */
  field: () => HTMLElement;
  /** Tells the field whether its text was refused: it then keeps it. */
  refuse: (isRefused: boolean) => void;
}

/** Changes of the same text, close in time, are undone together. */
const TOGETHER = 1500;
const KEPT = 200;
const PAUSE = 250;
/** Changes after which a number may be that of something else. */
const REORDERS = ["move", "group", "move_answer", "remove_answer"];

const key = (project: string) => `draft ${project}`;
const kinds = (moment: Moment) => moment.outline.parts.map(({ part }) => part).join(" ");
const failure = (reason: unknown) =>
  typeof reason === "object" && reason !== null
    ? (reason as { code?: string | null; message?: string })
    : { code: null, message: String(reason) };

export class Editor {
  now = $state.raw<Moment | null>(null);
  /** What the file has. */
  saved = $state("");
  error = $state("");
  /** Another program wrote in the file. */
  conflict = $state(false);
  /** Changes that were not saved the last time. */
  forgotten = $state<string | null>(null);
  selected = $state<number | null>(null);
  preview = $state.raw<core.Preview | null>(null);
  /** The last pages without mistakes. */
  pages = $state.raw<core.Preview | null>(null);
  answers = $state(false);
  /** Where the user goes on writing, after a text that now has a question. */
  next = $state.raw<{ from: number; part: number; after: number } | null>(null);
  /** Grows when the selected part is another one, or somewhere else. */
  arrivals = $state(0);
  tools = $state.raw<Tools | null>(null);
  /** Grows when the fields must show the outline again, even the one in use. */
  version = $state(0);
  past = $state.raw<Moment[]>([]);
  future = $state.raw<Moment[]>([]);
  isChanged = $derived(this.now !== null && this.now.source !== this.saved);

  #project: string;
  /** Grows when the parts, or the answers, have other numbers. What a field sends
   * with older numbers is refused. */
  numbers = $state(0);
  /** The fields with a text that the core refused: the source does not have it. */
  #refused = $state.raw<{ field: HTMLElement; message: string }[]>([]);
  /** What the user must know first. */
  problem = $derived(this.error || (this.#refused[0]?.message ?? ""));
  isRefused = $derived(this.#refused.length > 0);
  #last = { name: "", time: 0 };
  /** The changes are made one after the other. */
  #queue: Promise<unknown> = Promise.resolve();
  #timer: ReturnType<typeof setTimeout> | undefined;
  #drawing = false;
  #mustDraw = false;
  #closed = false;

  constructor(project: string) {
    this.#project = project;
  }

  async load() {
    this.error = "";
    try {
      const { source, outline } = await core.openDraft(this.#project);
      this.now = { source, outline };
      this.saved = source;
      this.conflict = false;
      this.past = [];
      this.future = [];
      this.#refused = [];
      this.version++;
      this.#draw();
      const draft = JSON.parse(stored(key(this.#project)) || "null") as string | null;
      this.forgotten = draft !== null && draft !== source ? draft : null;
    } catch (reason) {
      this.error = failure(reason).message ?? "";
    }
  }

  #run<T>(action: () => Promise<T>): Promise<T> {
    const done = this.#queue.then(action);
    this.#queue = done.catch(() => undefined);
    return done;
  }

  /** `name` is that of what changes: a text changes at each letter. */
  #show(next: Moment, name = "") {
    const former = this.now;
    if (!former || former.source === next.source) {
      this.now = next;
      return;
    }
    const time = Date.now();
    const isTogether =
      name !== "" && name === this.#last.name && time - this.#last.time < TOGETHER;
    if (!isTogether || this.past.length === 0) this.past = [...this.past, former].slice(-KEPT);
    this.#last = { name, time };
    this.future = [];
    this.#set(next);
  }

  #set(next: Moment) {
    if (this.now && kinds(this.now) !== kinds(next)) this.#renumber();
    this.now = next;
    store(key(this.#project), next.source === this.saved ? "" : JSON.stringify(next.source));
    this.#draw();
  }

  /** Makes a change, and tells whether the core accepted it. */
  change(change: core.Change, name = "", sender?: Sender): Promise<boolean> {
    const numbers = sender?.numbers ?? this.numbers;
    return this.#run(async () => {
      // The change before this one gave other numbers to the parts.
      if (!this.now || numbers !== this.numbers) return false;
      try {
        const former = this.now.outline.parts.length;
        const { source, outline, part } = await core.changeDraft(this.now.source, change);
        // The field goes away when a text is cut: its last letters come first.
        const isCut = kinds(this.now) !== kinds({ source, outline });
        if (isCut && sender?.isAhead()) return false;
        if (!sender && (isCut || REORDERS.includes(change.change))) {
          // A text that was refused would not stay in its field.
          if (this.showRefused(change)) return false;
        }
        this.error = "";
        this.#accept(sender);
        sender?.refuse(false);
        if (REORDERS.includes(change.change)) this.#renumber();
        this.#show({ source, outline }, name);
        if (name === "") {
          if (part !== null && part !== this.selected) this.arrivals++;
          this.selected = part;
        } else if (numbers !== this.numbers) {
          // The text has a question: the field that has it must show its part only.
          const after = this.tools?.after() ?? 0;
          this.version++;
          const { parts } = outline;
          const from = "part" in change ? (change.part ?? 0) : 0;
          const question = parts.findIndex((other, index) => index >= from && other.part !== "text");
          // The rest of the same text, or else the question.
          const last = from + parts.length - former;
          const hasRest = question < last && parts[question + 1]?.part === "text";
          const part = hasRest ? question + 1 : question;
          if (question >= 0) this.next = { from, part, after };
        }
        return true;
      } catch (reason) {
        const { code, message } = failure(reason);
        const problem = code ? t(`edit-error-${code}`) : (message ?? "");
        this.#accept(sender);
        sender?.refuse(true);
        this.error = sender ? "" : problem;
        if (sender) this.#refused = [...this.#refused, { field: sender.field(), message: problem }];
        return false;
      }
    });
  }

  /** The text of this field is no longer refused, nor are those that went away. */
  #accept(sender?: Sender) {
    const field = sender?.field();
    this.#refused = this.#refused.filter((one) => one.field !== field && one.field.isConnected);
  }

  /** Goes to a text that was refused, and tells whether there is one. That of what a
   * change removes does not count. */
  showRefused(change?: core.Change): boolean {
    let removed = "";
    if (change?.change === "remove") removed = `[data-part="${change.part}"] *`;
    if (change?.change === "remove_answer") {
      removed = `[data-part="${change.part}"] [data-answer="${change.answer}"] *`;
    }
    const isLeft = ({ field }: { field: HTMLElement }) =>
      field.isConnected && !(removed && field.matches(removed));
    const left = this.#refused.filter(isLeft);
    const field = left[0]?.field;
    if (!field) this.#refused = left;
    field?.scrollIntoView({ block: "nearest" });
    field?.focus();
    return field !== undefined;
  }

  /** A text that was refused cannot stay in its field. Its message does. */
  #renumber() {
    this.numbers++;
    this.error ||= this.#refused[0]?.message ?? "";
    this.#refused = [];
  }

  /** Once all the changes are made. */
  settled = () => this.#run(async () => undefined);

  /** The user wrote in the source itself. */
  write(source: string) {
    return this.#run(async () => {
      const { outline } = await core.readDraft(source);
      this.selected = null;
      this.error = "";
      this.#refused = [];
      this.#show({ source, outline }, "source");
    });
  }

  undo() {
    return this.#travel("past", "future");
  }
  redo() {
    return this.#travel("future", "past");
  }
  #travel(from: "past" | "future", to: "past" | "future") {
    return this.#run(async () => {
      const next = this[from].at(-1);
      if (!next || !this.now) return;
      this[from] = this[from].slice(0, -1);
      this[to] = [...this[to], this.now];
      this.#last.name = "";
      this.error = "";
      this.#refused = [];
      if ((this.selected ?? 0) >= next.outline.parts.length) this.selected = null;
      this.#set(next);
      this.#renumber();
      this.version++;
    });
  }

  /** Whether the file has what the window shows. `force` replaces what another
   * program wrote. */
  save(force = false): Promise<boolean> {
    return this.#run(async () => {
      if (!this.now) return false;
      const { source } = this.now;
      this.error = "";
      try {
        const old = force ? (await core.openDraft(this.#project)).source : this.saved;
        await core.saveDraft(this.#project, old, source);
        this.saved = source;
        this.conflict = false;
        this.forget();
        return true;
      } catch (reason) {
        const { code, message } = failure(reason);
        this.conflict = code === "changed";
        if (!this.conflict) this.error = message ?? "";
        return false;
      }
    });
  }

  restore() {
    const draft = this.forgotten;
    this.forgotten = null;
    if (draft !== null) void this.write(draft).then(() => this.version++);
  }
  forget() {
    this.forgotten = null;
    store(key(this.#project), "");
  }

  showAnswers(answers: boolean) {
    this.answers = answers;
    this.#draw(0);
  }

  close() {
    this.#closed = true;
    clearTimeout(this.#timer);
  }

  #draw(pause = PAUSE) {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => void this.#drawNow(), pause);
  }
  /** One at a time: only the last text matters. */
  async #drawNow() {
    this.#mustDraw = this.#drawing;
    if (this.#drawing || !this.now || this.#closed) return;
    this.#drawing = true;
    try {
      const preview = await core.previewDraft(this.#project, this.now.source, this.answers);
      this.preview = preview;
      if (preview.mistakes.length === 0) this.pages = preview;
    } catch (reason) {
      const message = failure(reason).message ?? "";
      this.preview = { pages: [], spots: [], mistakes: [{ place: null, message }] };
    } finally {
      this.#drawing = false;
    }
    if (this.#mustDraw) await this.#drawNow();
  }
}

export const option = (options: core.Options, name: string) =>
  options.values.find(([other]) => other === name)?.[1];
