import { FluentResource } from "@fluent/bundle";
import { readdirSync, readFileSync } from "node:fs";
import { expect, test } from "vitest";

const folder = new URL(".", import.meta.url);
const read = (name: string) => readFileSync(new URL(name, folder), "utf8");
const keys = (name: string) => new FluentResource(read(name)).body.map((m) => m.id).sort();
const files = readdirSync(folder).filter((name) => name.endsWith(".ftl"));

test.each(files)("%s has the same messages as English", (name) => {
  expect(keys(name)).toEqual(keys("en.ftl"));
  // A message with a syntax error is ignored.
  const written = read(name).match(/^[a-z][a-z_-]* =/gm);
  expect(written).toHaveLength(keys(name).length);
});

test("does not write 1 for the French form of 0 and 1", () => {
  expect(read("fr.ftl")).not.toMatch(/\[one\] 1\b/);
});
