import { expect, test } from "vitest";
import type { Association } from "./core";
import { search, status, toCheck } from "./students";

const sheet = (values: Partial<Association>): Association => ({
  student: 1,
  copy: 0,
  automatic: null,
  manual: null,
  name: null,
  shared: false,
  ...values,
});

test("tells how the student of a sheet is known", () => {
  const cases: [Partial<Association>, string, boolean][] = [
    [{}, "none", true],
    [{ automatic: "7", name: "Ada" }, "automatic", false],
    [{ automatic: "7", manual: "8", name: "Bob" }, "by-hand", false],
    [{ automatic: "7", manual: "NONE" }, "unknown", false],
    [{ automatic: "9" }, "unlisted", true],
    [{ automatic: "7", name: "Ada", shared: true }, "shared", true],
  ];
  for (const [values, expected, check] of cases) {
    expect(status(sheet(values), false)).toBe(expected);
    expect(toCheck(status(sheet(values), false))).toBe(check);
  }
  expect(status(sheet({ automatic: "7", name: "Ada", shared: true }), true)).toBe("automatic");
});

test("finds students whatever the accents", () => {
  const students = [
    { identifier: "12", name: "Éluard Paul" },
    { identifier: "34", name: "Curie Marie" },
  ];
  expect(search(students, "paul elu")).toEqual([students[0]]);
  expect(search(students, "34")).toEqual([students[1]]);
  expect(search(students, "")).toEqual(students);
});
