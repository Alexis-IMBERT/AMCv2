// New versions of the application. The state stays when a project is opened.
import * as core from "./core";
import { store, stored } from "./storage";

const AUTOMATIC = "updates";
const LAST = "updates-last";
const DAY = 24 * 60 * 60 * 1000;

/** Errors with their own message: the same names are in updates.rs. */
export const EXPLAINED = new Map([
  ["unpublished", "updates-unpublished"],
  ["connection", "updates-connection"],
]);

export class Updates {
  automatic = $state(stored(AUTOMATIC) !== "0");
  step = $state<"idle" | "looking" | "none" | "found" | "downloading" | "ready" | "installing">("idle");
  found = $state.raw<core.NewVersion | null>(null);
  progress = $state(0);
  /** Found without a request of the user, who must then see it. */
  isNews = $state(false);
  error = $state("");

  setAutomatic(isOn: boolean) {
    this.automatic = isOn;
    store(AUTOMATIC, isOn ? "1" : "0");
  }
  /** Once a day. The first time, the user has not read yet that it happens. */
  async start(now = Date.now()) {
    const last = Number(stored(LAST) ?? "0");
    if (last === 0) return store(LAST, "1");
    // The clock may have been wrong.
    if (!this.automatic || this.step !== "idle" || (last <= now && now - last < DAY)) return;
    await this.look(now);
    // Nobody asked: the network may be off.
    this.error = "";
    this.isNews = this.found !== null;
    if (!this.found) this.step = "idle";
  }
  async look(now = Date.now()) {
    if (this.step === "looking" || this.step === "downloading") return;
    this.step = "looking";
    this.error = "";
    try {
      this.found = await core.lookForUpdate();
      this.step = this.found ? "found" : "none";
      store(LAST, String(now));
    } catch (reason) {
      this.error = String(reason);
      this.step = "idle";
    }
  }
  async download() {
    if (this.step !== "found") return;
    this.step = "downloading";
    this.progress = 0;
    this.error = "";
    try {
      await core.downloadUpdate((part) => (this.progress = part));
      this.step = "ready";
    } catch (reason) {
      this.error = String(reason);
      this.step = "found";
    }
  }
  async install() {
    if (this.step !== "ready") return;
    this.step = "installing";
    this.error = "";
    try {
      await core.installUpdate();
    } catch (reason) {
      this.error = String(reason);
      this.step = "ready";
    }
  }
  async open() {
    this.error = "";
    try {
      await core.openRelease();
    } catch (reason) {
      this.error = String(reason);
    }
  }
}

export const updates = new Updates();
