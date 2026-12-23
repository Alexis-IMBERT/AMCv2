import { beforeEach, expect, test, vi } from "vitest";
import { accountProblem, noAccount, storeAccount, storedAccount, storedMessage, storeMessage } from "./mail";

beforeEach(() => {
  const stored = new Map<string, string>();
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => stored.get(key) ?? null,
    setItem: (key: string, value: string) => stored.set(key, value),
  });
});

test("keeps the account and the message of each project", () => {
  expect(storedAccount()).toBeNull();
  const account = { ...noAccount, host: "smtp.example.org", port: 587 };
  storeAccount(account);
  expect(storedAccount()).toEqual(account);
  const message = { column: null, subject: "Exam", text: "Hello", html: false };
  storeMessage("/a", message);
  expect(storedMessage("/a")).toEqual(message);
  expect(storedMessage("/b")).toBeNull();
});

test("ignores what it cannot use", () => {
  for (const text of ["{", "3", "null", '{"host":3}']) {
    localStorage.setItem("mail-account", text);
    expect(storedAccount()).toBeNull();
  }
});

test("tells what is missing in the account", () => {
  const account = { ...noAccount, sender: "me@example.org" };
  expect(accountProblem(noAccount)).toBe("mail-no-sender");
  expect(accountProblem(account)).toBe("mail-no-host");
  expect(accountProblem({ ...account, sendmail: true })).toBeNull();
  expect(accountProblem({ ...account, host: "smtp" })).toBeNull();
  expect(accountProblem({ ...account, host: "smtp", port: 0 })).toBe("mail-no-port");
});
