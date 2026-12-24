import { expect, test, vi } from "vitest";
import { described, note, noteError, report } from "./feedback";

const kinds: Record<string, string> = { "no /home/ada/exam.tex": "amc_latex::Error::Missing" };
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (name: string, values?: { message: string }) =>
    Promise.resolve(name === "program" ? "AMCv2 1.2.3, linux x86_64" : kinds[values?.message ?? ""]),
}));

test("shows when each step was done", () => {
  const steps = [
    { time: 1000, name: "tab mail" },
    { time: 9000, name: "marks", duration: 12, error: "setting" },
    { time: 10000, name: "prepare", duration: null },
  ];
  expect(described(steps, 11000)).toBe("-10 s  tab mail\n-2 s  marks  12 ms  ERROR setting\n-1 s  prepare  running");
});

test("never has the message of an error", async () => {
  note({ name: "tab subject" });
  // The report waits for the kind.
  void noteError(note({ name: "prepare", duration: 5 }), "no /home/ada/exam.tex");
  await noteError(note({ name: "save_settings", duration: 6 }), { code: "setting", message: "Ada" });
  await noteError(note({ name: "marks", duration: 7 }), "Ada has two sheets");
  const text = await report();
  expect(text).toContain("AMCv2 1.2.3, linux x86_64");
  expect(text).toContain("prepare  5 ms  ERROR amc_latex::Error::Missing");
  expect(text).toContain("save_settings  6 ms  ERROR setting");
  expect(text).toContain("marks  7 ms  ERROR error");
  expect(text).not.toMatch(/ada/i);
});

test("keeps the last steps only", async () => {
  for (let index = 0; index < 60; index += 1) note({ name: `step ${index}` });
  const text = await report();
  expect(text).not.toContain("step 19\n");
  expect(text.split("\n")).toHaveLength(42);
});
