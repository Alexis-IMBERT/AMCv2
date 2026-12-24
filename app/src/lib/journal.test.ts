import { expect, test } from "vitest";
import { described } from "./journal";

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

test("cuts what is long", () => {
  expect(described(new ArrayBuffer(12))).toBe("12 bytes");
  expect(String(described("a".repeat(9000)))).toHaveLength(4001);
  expect(described(undefined)).toBeNull();
});
