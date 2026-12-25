// Journal of what the application does. It is written on this computer only,
// unless the user refuses it.
import { invoke } from "@tauri-apps/api/core";
import { store, stored } from "./storage";

/** From `version.txt`, see `vite.config.ts`. */
declare const __VERSION__: string;

const KEY = "journal";
/** The first versions keep a journal if the user did not choose. */
export const isOnByDefault = (version = __VERSION__) => version.startsWith("0.");
/** A longer value is cut: some have all the students. */
const LONGEST = 4000;

export function isJournalOn(version = __VERSION__): boolean {
  const chosen = stored(KEY);
  return chosen === null ? isOnByDefault(version) : chosen === "1";
}

export function setJournal(isOn: boolean) {
  if (!isOn) record({ event: "off" });
  store(KEY, isOn ? "1" : "0");
  if (isOn) start();
}

/** Also when the application starts: what follows is one session. */
export const start = () => record({ event: "on", version: __VERSION__, program: navigator.userAgent });

/** What the journal shows of a value, without the passwords. */
export function described(value: unknown): unknown {
  if (value instanceof ArrayBuffer) return `${value.byteLength} bytes`;
  const text = JSON.stringify(value, (key, inner: unknown) =>
    /password/i.test(key) && inner ? "(hidden)" : inner,
  );
  if (text === undefined) return null;
  return text.length > LONGEST ? `${text.slice(0, LONGEST)}…` : (JSON.parse(text) as unknown);
}

/** Never fails: the journal must not stop the work. */
export function record(event: Record<string, unknown>) {
  if (!isJournalOn()) return;
  const line = JSON.stringify({ time: new Date().toISOString(), ...event });
  invoke("write_journal", { line }).catch(() => undefined);
}

export const journalFile = () => invoke<string>("journal_file");
