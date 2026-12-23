import { expect, test } from "vitest";
import type { ReadPage, Reading } from "./core";
import { entries, key, matches, sheetName } from "./pages";

const page = (student: number, number: number, changes: Partial<ReadPage> = {}): ReadPage => ({
  student,
  page: number,
  copy: 0,
  scan: "scan.png",
  scanned_at: 1,
  corrected_at: null,
  error: 0,
  sensitivity: 0,
  overwritten: 0,
  ...changes,
});

const reading: Reading = {
  pages: [page(2, 1, { sensitivity: 9 }), page(1, 2, { error: 4, corrected_at: 5 }), page(10, 1)],
  missing: [{ student: 1, page: 1, copy: 0 }],
  unrecognized: [],
  sensitivity_limit: 8,
  error_limit: 3,
};

test("sorts read and missing pages by sheet", () => {
  expect(entries(reading).map(key)).toEqual(["1/1:0", "1/2:0", "2/1:0", "10/1:0"]);
});

test("filters the pages", () => {
  const shown = (filter: Parameters<typeof matches>[1]) =>
    entries(reading).filter((entry) => matches(entry, filter)).map(key);
  // A corrected page was looked at.
  expect(shown("check")).toEqual(["2/1:0"]);
  expect(shown("corrected")).toEqual(["1/2:0"]);
  expect(shown("missing")).toEqual(["1/1:0"]);
});

test("names the photocopies", () => {
  expect(sheetName({ student: 3, copy: 0 })).toBe("3");
  expect(sheetName({ student: 3, copy: 2 })).toBe("3:2");
});
