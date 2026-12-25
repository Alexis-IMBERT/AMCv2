import { expect, test } from "vitest";
import type { ReadPage, Reading } from "./core";
import { enlarged, entries, key, matches, sheetName } from "./pages";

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
  verified: false,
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
  expect(shown("verified")).toEqual([]);
  // A page that is missing cannot be verified.
  expect(shown("unverified")).toEqual(["1/2:0", "2/1:0", "10/1:0"]);
});

test("does not ask to check again a page that was verified", () => {
  const verified = { ...reading, pages: [page(2, 1, { sensitivity: 9, verified: true })] };
  const shown = (filter: Parameters<typeof matches>[1]) =>
    entries(verified).filter((entry) => matches(entry, filter)).map(key);
  expect(shown("check")).toEqual([]);
  expect(shown("verified")).toEqual(["2/1:0"]);
});

test("names the photocopies", () => {
  expect(sheetName({ student: 3, copy: 0 })).toBe("3");
  expect(sheetName({ student: 3, copy: 2 })).toBe("3:2");
});

test("shows the least sure pages first", () => {
  const pages = [
    page(1, 1, { sensitivity: 4 }),
    page(2, 1, { error: 6 }),
    page(3, 1, { sensitivity: 9, corrected_at: 5 }),
    page(4, 1, { sensitivity: -3 }),
  ];
  const sorted = entries({ ...reading, pages }, "doubt");
  expect(sorted.map(key)).toEqual(["2/1:0", "3/1:0", "1/1:0", "1/1:0", "4/1:0"]);
  expect(sorted.map(({ doubt }) => doubt)).toEqual([2, 9 / 8, 0.5, 0, 0]);
  const strict = entries({ ...reading, pages, sensitivity_limit: 0 }, "doubt");
  expect(strict.map(key).slice(0, 3)).toEqual(["1/1:0", "3/1:0", "2/1:0"]);
});

test("enlarges a box around its center", () => {
  const box: [number, number][] = [[1, 1], [3, 1], [3, 3], [1, 3]];
  expect(enlarged(box, 2)).toEqual([[0, 0], [4, 0], [4, 4], [0, 4]]);
});
