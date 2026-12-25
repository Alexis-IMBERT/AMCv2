// Order of the work on a project, and what each step needs.
import type { Overview } from "./core";
import type { GroupName } from "./settings";

export const steps = ["subject", "pages", "marks", "students", "results", "mail"] as const;
export type Step = (typeof steps)[number];
export type Tab = "overview" | Step;

/** What must be done first. */
export type Need = "documents" | "scans" | "marks" | "students" | "annotated";

/** Settings of each step. */
export const stepSettings: Partial<Record<Step, GroupName[]>> = {
  subject: ["subject"],
  pages: ["reading", "scans"],
  marks: ["marks"],
  students: ["students"],
  results: ["export", "annotation"],
};

/** Why a step is locked. A step that already has data, maybe from AMC, is open. */
export function need(step: Step, project: Overview): Need | null {
  const { sheets, captured_pages, associated } = project.summary;
  switch (step) {
    case "subject":
      return null;
    case "pages":
      return sheets > 0 || captured_pages > 0 ? null : "documents";
    case "marks":
      return captured_pages > 0 ? null : (need("pages", project) ?? "scans");
    case "students":
      return associated > 0 ? null : need("results", project);
    case "results":
      return isDone("marks", project) ? null : (need("marks", project) ?? "marks");
    case "mail":
      if (project.sent > 0) return null;
      if (associated === 0) return need("students", project) ?? "students";
      return project.annotated > 0 ? null : (need("results", project) ?? "annotated");
  }
}

export function isDone(step: Step, project: Overview): boolean {
  const { sheets, captured_pages, marks, associated } = project.summary;
  switch (step) {
    case "subject":
      return sheets > 0;
    case "pages":
      return captured_pages > 0;
    case "marks":
      // Without any scan, the only mark is that of a perfect sheet.
      return captured_pages > 0 && marks > 0;
    case "students":
      return associated > 0;
    case "results":
      return project.annotated > 0;
    case "mail":
      return project.sent > 0;
  }
}

/** First step that is left to do. */
export const nextStep = (project: Overview): Step | undefined =>
  steps.find((step) => !isDone(step, project) && need(step, project) === null);
