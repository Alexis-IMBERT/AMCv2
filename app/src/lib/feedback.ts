// What the user can publish about a problem. The names of the commands, of the tabs
// and of the kinds of errors are written in the program: nothing here comes from a
// project. The journal (journal.ts) has everything, but is never published.
import { invoke } from "@tauri-apps/api/core";

export interface Step {
  /** In milliseconds. */
  time: number;
  name: string;
  /** Of a command, in milliseconds. Null while it runs. */
  duration?: number | null;
  /** Kind of the error, without its message. */
  error?: string;
}

const KEPT = 40;
const steps: Step[] = [];
/** Kinds of errors that the core has not given yet. */
const pending = new Set<Promise<void>>();

export function note(values: Omit<Step, "time">): Step {
  const step = { time: Date.now(), ...values };
  steps.push(step);
  if (steps.length > KEPT) steps.shift();
  return step;
}

export async function noteError(step: Step, reason: unknown) {
  const { code, message } = (typeof reason === "object" && reason !== null ? reason : {}) as {
    code?: string | null;
    message?: string;
  };
  step.error = code ?? "error";
  if (code) return;
  const asked = invoke<string | null>("error_kind", { message: message ?? String(reason) })
    .then((kind) => {
      if (kind) step.error = kind;
    })
    .catch(() => undefined);
  pending.add(asked);
  await asked;
  pending.delete(asked);
}

export function described(steps: Step[], now: number): string {
  return steps
    .map(({ time, name, duration, error }) =>
      [
        `-${Math.round((now - time) / 1000)} s`,
        name,
        duration === undefined ? "" : duration === null ? "running" : `${duration} ms`,
        error ? `ERROR ${error}` : "",
      ]
        .filter(Boolean)
        .join("  "),
    )
    .join("\n");
}

export async function report(): Promise<string> {
  await Promise.all(pending);
  const program = await invoke<string>("program");
  return `${program}\n\n${described(steps, Date.now())}`;
}

export const openIssue = (title: string, body: string) =>
  invoke<boolean>("open_issue", { title, body });

/** Errors of the window itself: only their class is kept. */
export function watchWindow() {
  const failed = (reason: unknown) =>
    note({ name: "window", error: reason instanceof Error ? reason.constructor.name : "error" });
  addEventListener("error", (event) => failed(event.error));
  addEventListener("unhandledrejection", (event) => failed(event.reason));
}
