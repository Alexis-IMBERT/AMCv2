import { afterEach, expect, test, vi } from "vitest";

import { store, stored } from "./storage";

afterEach(() => vi.unstubAllGlobals());

test("a choice stays when it cannot be saved", () => {
  const saved = new Map([["a", "old"]]);
  let isFull = true;
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => saved.get(key) ?? null,
    setItem: (key: string, value: string) => {
      if (isFull) throw new DOMException("full", "QuotaExceededError");
      saved.set(key, value);
    },
  });
  expect(stored("a")).toBe("old");
  store("a", "new");
  expect(stored("a")).toBe("new");
  isFull = false;
  store("a", "saved");
  expect(stored("a")).toBe("saved");
  expect(saved.get("a")).toBe("saved");
});

test("nothing is read from a closed storage", () => {
  vi.stubGlobal("localStorage", {
    getItem: () => {
      throw new DOMException("closed", "SecurityError");
    },
  });
  expect(stored("b")).toBeNull();
});
