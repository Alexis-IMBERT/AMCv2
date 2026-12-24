// Journal of what the application does. It is written on this computer only, when
// the user asks for it.
import { invoke } from "@tauri-apps/api/core";

const KEY = "journal";
/** A longer value is cut: some have all the students. */
const LONGEST = 4000;

export const isJournalOn = () => localStorage.getItem(KEY) === "1";

export function setJournal(isOn: boolean) {
  if (!isOn) record({ event: "off" });
  localStorage.setItem(KEY, isOn ? "1" : "0");
  if (isOn) record({ event: "on", program: navigator.userAgent });
}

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
