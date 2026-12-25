import { FluentResource } from "@fluent/bundle";
import { beforeEach, expect, test } from "vitest";
import en from "../locales/en.ftl?raw";
import { guides, place, restart, textOf, turnOff, visit, type Screen } from "./guide";

const sources = import.meta.glob<string>("./*.svelte", {
  query: "?raw",
  import: "default",
  eager: true,
});
const screens = Object.keys(guides) as Screen[];

beforeEach(() => {
  const values = new Map<string, string>();
  globalThis.localStorage = {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => void values.set(key, value),
  } as Storage;
});

test("has a text and an element for each bubble", () => {
  const texts = new Set(new FluentResource(en).body.map(({ id }) => id));
  const code = Object.values(sources).join("\n");
  for (const screen of screens) {
    for (const name of guides[screen]) {
      expect(texts, textOf(screen, name)).toContain(textOf(screen, name));
      if (name !== "start") {
        // Without the whole code in the message.
        expect(code.includes(`"${screen}-${name}"`), `${screen}-${name}`).toBe(true);
      }
    }
  }
});

test("shows itself once on each screen", () => {
  expect(visit("subject")).toBe(true);
  expect(visit("subject")).toBe(false);
  expect(visit("pages")).toBe(true);
  turnOff();
  expect(visit("marks")).toBe(false);
  restart("pages");
  expect(visit("pages")).toBe(false);
  expect(visit("subject")).toBe(true);
  localStorage.setItem("guide", "[");
  expect(visit("subject")).toBe(true);
});

test("keeps the bubble in the window", () => {
  const view = { width: 800, height: 600 };
  const bubble = { width: 300, height: 150 };
  const target = { left: 100, top: 100, right: 200, bottom: 130 };
  expect(place(target, bubble, view)).toEqual({ left: 100, top: 142 });
  const low = { left: 700, top: 500, right: 790, bottom: 530 };
  expect(place(low, bubble, view)).toEqual({ left: 488, top: 338 });
  const whole = { left: 0, top: 0, right: 800, bottom: 600 };
  expect(place(whole, bubble, view)).toEqual({ left: 12, top: 438 });
});
