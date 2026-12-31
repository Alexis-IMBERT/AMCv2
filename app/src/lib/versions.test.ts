import { beforeEach, expect, test, vi } from "vitest";

const core = vi.hoisted(() => ({ lookForUpdate: vi.fn(), downloadUpdate: vi.fn(), installUpdate: vi.fn() }));
vi.mock("./core", () => core);
import english from "../locales/en.ftl?raw";
import rust from "../../src-tauri/src/updates.rs?raw";
import { EXPLAINED, Updates } from "./versions.svelte";

const DAY = 24 * 60 * 60 * 1000;
const NOW = 1000 * DAY;

beforeEach(() => {
  const saved = new Map<string, string>();
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => saved.get(key) ?? null,
    setItem: (key: string, value: string) => saved.set(key, value),
  });
  core.lookForUpdate.mockReset().mockResolvedValue(null);
  core.downloadUpdate.mockReset();
});

test("looks once a day, but not the first time", async () => {
  await new Updates().start(NOW);
  expect(core.lookForUpdate).toHaveBeenCalledTimes(0);
  await new Updates().start(NOW);
  await new Updates().start(NOW + DAY - 1);
  expect(core.lookForUpdate).toHaveBeenCalledTimes(1);
  await new Updates().start(NOW + DAY);
  expect(core.lookForUpdate).toHaveBeenCalledTimes(2);
});

test("asks nothing if the user refuses", async () => {
  await new Updates().start(NOW);
  new Updates().setAutomatic(false);
  const updates = new Updates();
  await updates.start(NOW);
  expect(core.lookForUpdate).toHaveBeenCalledTimes(0);
  await updates.look(NOW);
  expect(updates.step).toBe("none");
});

test("only shows an error to a user who asked", async () => {
  await new Updates().start(NOW);
  core.lookForUpdate.mockRejectedValue("offline");
  const updates = new Updates();
  await updates.start(NOW);
  expect([updates.step, updates.error]).toEqual(["idle", ""]);
  await updates.look(NOW);
  expect([updates.step, updates.error]).toEqual(["idle", "offline"]);
});

test("a download that fails can be tried again", async () => {
  core.lookForUpdate.mockResolvedValue({ version: "9.0.0", can_install: true });
  const updates = new Updates();
  await updates.look(NOW);
  core.downloadUpdate.mockRejectedValueOnce("cut").mockResolvedValueOnce(undefined);
  await updates.download();
  expect([updates.step, updates.error]).toEqual(["found", "cut"]);
  await updates.download();
  expect([updates.step, updates.error]).toEqual(["ready", ""]);
});

test("shows what it found by itself, but not twice what was asked", async () => {
  core.lookForUpdate.mockResolvedValue({ version: "9.0.0", can_install: false });
  const asked = new Updates();
  await asked.look(NOW);
  expect(asked.isNews).toBe(false);
  const updates = new Updates();
  await updates.start(NOW + DAY);
  expect([updates.step, updates.isNews]).toEqual(["found", true]);
});

test("installs once", async () => {
  const updates = new Updates();
  updates.step = "ready";
  core.installUpdate.mockReset().mockRejectedValueOnce("disk full");
  await Promise.all([updates.install(), updates.install()]);
  expect(core.installUpdate).toHaveBeenCalledTimes(1);
  expect([updates.step, updates.error]).toEqual(["ready", "disk full"]);
});

test("explains the errors of the application", () => {
  for (const [name, message] of EXPLAINED) {
    expect(rust).toContain(`: &str = "${name}";`);
    expect(english).toContain(`\n${message} = `);
  }
});
