// Choices for the emails that stay on this computer. AMC reads the account of its
// own preferences, and a change of the project would make the sheets out of date.
import type { MailAccount, MailText } from "./core";
import * as storage from "./storage";

const ACCOUNT = "mail-account";
const messageKey = (project: string) => `mail-message:${project}`;

export const noAccount: MailAccount = {
  sendmail: false,
  host: "",
  port: null,
  security: "starttls",
  user: "",
  sender: "",
  cc: "",
  bcc: "",
  delay: 0,
};

/** What was stored, if it has the same kind of values as `model`. */
function read<T extends object>(key: string, model: T): T | null {
  try {
    const stored: unknown = JSON.parse(storage.stored(key) ?? "null");
    if (typeof stored !== "object" || !stored) return null;
    const same = Object.entries(model).every(([name, value]) => {
      const other = (stored as Record<string, unknown>)[name];
      return value === null || other === null
        ? other === null || ["string", "number"].includes(typeof other)
        : typeof other === typeof value;
    });
    return same ? (stored as T) : null;
  } catch {
    return null;
  }
}

export const storedAccount = () => read(ACCOUNT, noAccount);
export const storeAccount = (account: MailAccount) =>
  storage.store(ACCOUNT, JSON.stringify(account));

export const storedMessage = (project: string) =>
  read<MailText>(messageKey(project), { column: null, subject: "", text: "", html: false });
export const storeMessage = (project: string, message: MailText) =>
  storage.store(messageKey(project), JSON.stringify(message));

/** Why the account cannot send anything, as the name of a message. */
export function accountProblem(account: MailAccount): string | null {
  if (!account.sender.trim()) return "mail-no-sender";
  if (account.sendmail) return null;
  if (!account.host.trim()) return "mail-no-host";
  const { port } = account;
  if (port !== null && !(Number.isInteger(port) && port > 0 && port < 65536)) return "mail-no-port";
  return null;
}
