import { FluentResource } from "@fluent/bundle";
import { expect, test } from "vitest";
import en from "../locales/en.ftl?raw";
import { choiceText, groups, isForgotten, namesStudents, thresholdProblem } from "./settings";

test("has a text for each option and each choice", () => {
  const texts = new Set(new FluentResource(en).body.map(({ id }) => id));
  const wanted = groups.flatMap(({ name, fields }) => [
    `set-${name}`,
    ...fields.flatMap(({ name, hint, choices }) => [
      `set-${name}`,
      ...(hint ? [`set-${name}-hint`] : []),
      ...(choices ?? []).flatMap(([, text]) => (text ? [choiceText(name, text)] : [])),
    ]),
  ]);
  expect(wanted.filter((id) => !texts.has(id))).toEqual([]);
});

test("knows what AMC keeps", () => {
  const names = groups.flatMap(({ fields }) => fields.map(({ name }) => name));
  expect(names.filter(isForgotten)).toHaveLength(26);
  expect(["annote_position", "annote_rtl", "seuil"].some(isForgotten)).toBe(false);
});

test("warns about the thresholds", () => {
  const problem = (seuil: string, seuil_up: string, letters: boolean) =>
    thresholdProblem({ seuil, seuil_up }, letters);
  expect(problem("0.15", "1", false)).toBeNull();
  expect(problem("0,15", "1", true)).toBe("letters");
  expect(problem("0.5", "1", true)).toBeNull();
  expect(problem("0.5", "0,5", true)).toBe("order");
  expect(problem("", "1", true)).toBeNull();
});

test("knows whether the files have the names of the students", () => {
  for (const model of ["", "(N)-(ID)", "exam (id)", "(surname)"]) {
    expect(namesStudents(model), model).toBe(true);
  }
  for (const model of ["exam", "(N)", "exam(versionsuffix)", "()"]) {
    expect(namesStudents(model), model).toBe(false);
  }
});
