import { expect, test, vi } from "vitest";
import { described, isJournalOn } from "./journal";

test("never shows a password", () => {
  const values = { project: "/a", password: "secret", account: { user: "me", Password: "x" } };
  const shown = described(values);
  expect(shown).toEqual({
    project: "/a",
    password: "(hidden)",
    account: { user: "me", Password: "(hidden)" },
  });
  expect(described({ password: null })).toEqual({ password: null });
});

test("is on by default in the first versions only, and follows the choice of the user", () => {
  let chosen: string | null = null;
  vi.stubGlobal("localStorage", { getItem: () => chosen });
  expect([isJournalOn("0.1.0"), isJournalOn("1.0.0"), isJournalOn("10.0.0")]).toEqual([true, false, false]);
  chosen = "0";
  expect(isJournalOn("0.1.0")).toBe(false);
  chosen = "1";
  expect(isJournalOn("1.0.0")).toBe(true);
});

test("cuts what is long", () => {
  expect(described(new ArrayBuffer(12))).toBe("12 bytes");
  expect(String(described("a".repeat(9000)))).toHaveLength(4001);
  expect(described(undefined)).toBeNull();
});
