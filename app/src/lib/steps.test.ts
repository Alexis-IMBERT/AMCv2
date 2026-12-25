import { expect, test } from "vitest";
import type { Overview } from "./core";
import { need, nextStep, steps } from "./steps";

const project = (
  summary: Partial<Overview["summary"]>,
  { annotated = 0, sent = 0 } = {},
): Overview => ({
  name: "exam",
  kept: null,
  directory: "/exam",
  outdated: false,
  annotated,
  sent,
  summary: {
    sheets: 0,
    pages: 0,
    questions: 0,
    captured_pages: 0,
    failed_scans: 0,
    marks: 0,
    associated: 0,
    ...summary,
  },
});
const needs = (project: Overview) => steps.map((step) => need(step, project));

test("opens the steps one after the other", () => {
  const made = { sheets: 5 };
  const read = { ...made, captured_pages: 10 };
  const marked = { ...read, marks: 5 };
  const associated = { ...marked, associated: 5 };
  const expected: [Overview, ReturnType<typeof needs>, string | undefined][] = [
    [project({}), [null, "documents", "documents", "documents", "documents", "documents"], "subject"],
    [project(made), [null, null, "scans", "scans", "scans", "scans"], "pages"],
    // This mark is that of a perfect sheet.
    [project({ ...made, marks: 1 }), [null, null, "scans", "scans", "scans", "scans"], "pages"],
    [project(read), [null, null, null, "marks", "marks", "marks"], "marks"],
    [project(marked), [null, null, null, null, null, "students"], "students"],
    [project(associated), [null, null, null, null, null, "annotated"], "results"],
    [project(associated, { annotated: 5 }), [null, null, null, null, null, null], "mail"],
    [project(associated, { annotated: 5, sent: 5 }), [null, null, null, null, null, null], undefined],
  ];
  for (const [project, wanted, next] of expected) {
    expect(needs(project)).toEqual(wanted);
    expect(nextStep(project)).toBe(next);
  }
});

test("opens the steps that already have data", () => {
  // The subject of an old project may be missing.
  expect(needs(project({ captured_pages: 4, associated: 2 }))).toEqual([
    null,
    null,
    null,
    null,
    "marks",
    "marks",
  ]);
  expect(need("mail", project({}, { sent: 1 }))).toBeNull();
});
